//! Networking — loopback round trips, pipelining, and concurrent I/O.

use crate::parallelism::with_workers;
use criterion::{Criterion, Throughput, criterion_group};
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream, UdpSocket};
use std::thread;
use std::time::Duration;

const REQUEST: [u8; 8] = *b"12345678";
const STOP: [u8; 8] = [0; 8];
const BATCH: usize = 16;
const CONNECTIONS: usize = 4;
const TIMEOUT: Duration = Duration::from_secs(10);

const HTTP_REQUEST: &[u8] = b"GET /echo HTTP/1.1\r\nHost: localhost\r\n\r\n";
const HTTP_HEADER: &[u8] = b"HTTP/1.1 200 OK\r\nContent-Length: 8\r\n\r\n";

fn with_tcp_server(
    connections: usize,
    serve: impl Fn(TcpStream) + Sync,
    measure: impl FnOnce(&[TcpStream]),
) {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let address = listener.local_addr().unwrap();

    thread::scope(|scope| {
        let mut clients = Vec::with_capacity(connections);
        let serve = &serve;
        for _ in 0..connections {
            let client = TcpStream::connect(address).unwrap();
            let (server, _) = listener.accept().unwrap();
            client.set_nodelay(true).unwrap();
            client.set_read_timeout(Some(TIMEOUT)).unwrap();
            client.set_write_timeout(Some(TIMEOUT)).unwrap();
            server.set_nodelay(true).unwrap();
            server.set_write_timeout(Some(TIMEOUT)).unwrap();
            scope.spawn(move || serve(server));
            clients.push(client);
        }
        measure(&clients);
        // The client sockets close before the scope joins the server handlers.
    });
}

fn serve_tcp(mut stream: TcpStream) {
    let mut request = [0; REQUEST.len()];
    loop {
        match stream.read_exact(&mut request) {
            Ok(()) => stream.write_all(&request).unwrap(),
            Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return,
            Err(error) => panic!("TCP server read failed: {error}"),
        }
    }
}

fn tcp_round_trips(mut stream: &TcpStream, count: usize) -> u64 {
    let mut response = [0; REQUEST.len()];
    for _ in 0..count {
        stream.write_all(&REQUEST).unwrap();
        stream.read_exact(&mut response).unwrap();
        assert_eq!(response, REQUEST);
    }
    count as u64
}

fn with_udp_server(measure: impl FnOnce(&UdpSocket)) {
    let client = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let server = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    client.connect(server.local_addr().unwrap()).unwrap();
    server.connect(client.local_addr().unwrap()).unwrap();
    client.set_read_timeout(Some(TIMEOUT)).unwrap();
    client.set_write_timeout(Some(TIMEOUT)).unwrap();
    // Bound the receive so the scope can still join if the client panics.
    server.set_read_timeout(Some(TIMEOUT * 2)).unwrap();
    server.set_write_timeout(Some(TIMEOUT)).unwrap();

    thread::scope(|scope| {
        scope.spawn(move || {
            let mut request = [0; REQUEST.len() + 1];
            loop {
                match server.recv(&mut request) {
                    Ok(size) if &request[..size] == STOP.as_slice() => return,
                    Ok(size) => assert_eq!(server.send(&request[..size]).unwrap(), size),
                    Err(error)
                        if matches!(
                            error.kind(),
                            io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                        ) =>
                    {
                        return;
                    }
                    Err(error) => panic!("UDP server receive failed: {error}"),
                }
            }
        });
        measure(&client);
        assert_eq!(client.send(&STOP).unwrap(), STOP.len());
    });
}

//? This server accepts one fixed request and emits a fixed HTTP/1.1 response
//? over a persistent TCP connection. It measures framing bytes and I/O, with
//? an echo-sized body and without a general HTTP parser or framework.
fn serve_http(mut stream: TcpStream) {
    let mut request = [0; HTTP_REQUEST.len()];
    let mut response = [0; HTTP_HEADER.len() + REQUEST.len()];
    response[..HTTP_HEADER.len()].copy_from_slice(HTTP_HEADER);
    response[HTTP_HEADER.len()..].copy_from_slice(&REQUEST);
    loop {
        match stream.read_exact(&mut request) {
            Ok(()) => {
                assert_eq!(request.as_slice(), HTTP_REQUEST);
                stream.write_all(&response).unwrap();
            }
            Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return,
            Err(error) => panic!("HTTP server read failed: {error}"),
        }
    }
}

fn benchmark_networking(c: &mut Criterion) {
    let mut group = c.benchmark_group("10_networking/loopback");
    group.throughput(Throughput::Elements(BATCH as u64));

    //? TCP is a byte stream, so read_exact completes the fixed-size frame
    //? even when a read returns only part of it. UDP delivers one datagram
    //? per receive, with no built-in recovery for a dropped datagram.
    group.bench_function("tcp_sequential", |b| {
        with_tcp_server(1, serve_tcp, |clients| {
            b.iter(|| tcp_round_trips(&clients[0], BATCH));
        });
    });
    group.bench_function("tcp_pipelined", |b| {
        with_tcp_server(1, serve_tcp, |clients| {
            let mut stream = &clients[0];
            let mut requests = [0; BATCH * REQUEST.len()];
            for request in requests.chunks_exact_mut(REQUEST.len()) {
                request.copy_from_slice(&REQUEST);
            }
            let mut responses = [0; BATCH * REQUEST.len()];
            // Submit all 16 frames before waiting for any of the replies.
            b.iter(|| {
                stream.write_all(&requests).unwrap();
                stream.read_exact(&mut responses).unwrap();
                assert_eq!(responses, requests);
            });
        });
    });

    group.bench_function("udp_sequential", |b| {
        with_udp_server(|socket| {
            let mut response = [0; REQUEST.len() + 1];
            b.iter(|| {
                for _ in 0..BATCH {
                    assert_eq!(socket.send(&REQUEST).unwrap(), REQUEST.len());
                    let size = socket.recv(&mut response).unwrap();
                    assert_eq!(&response[..size], &REQUEST);
                }
            });
        });
    });

    //? Four warm clients can overlap their round trips on separate sockets.
    //? All rows still finish the same number of requests per iteration.
    group.bench_function("tcp_concurrent", |b| {
        with_tcp_server(CONNECTIONS, serve_tcp, |clients| {
            with_workers(
                CONNECTIONS,
                |index| tcp_round_trips(&clients[index], BATCH / CONNECTIONS),
                |dispatch| {
                    assert_eq!(dispatch(), BATCH as u64);
                    b.iter(dispatch);
                },
            );
        });
    });

    group.bench_function("http_keep_alive", |b| {
        with_tcp_server(1, serve_http, |clients| {
            let mut stream = &clients[0];
            let mut response = [0; HTTP_HEADER.len() + REQUEST.len()];
            b.iter(|| {
                for _ in 0..BATCH {
                    stream.write_all(HTTP_REQUEST).unwrap();
                    stream.read_exact(&mut response).unwrap();
                    assert_eq!(&response[..HTTP_HEADER.len()], HTTP_HEADER);
                    assert_eq!(&response[HTTP_HEADER.len()..], &REQUEST);
                }
            });
        });
    });
    group.finish();
}

criterion_group!(networking_benchmarks, benchmark_networking);
