// Copyright (c) 2025 wolmibo
// SPDX-License-Identifier: MIT

use std::{
    fmt::Display,
    io::{
        self,
        stdin,
        Read
    },
    net::{
        AddrParseError,
        IpAddr,
        Ipv4Addr,
        Ipv6Addr,
        SocketAddr,
        TcpListener
    },
    process::Command,
};

use base64::{
    prelude::BASE64_URL_SAFE_NO_PAD,
    Engine
};

use clap::{
    Parser,
    ValueEnum
};

use sha3::{
    Digest, 
    Sha3_256
};

mod http;
use http::*;

mod percent_encode;
use percent_encode::*;





const LOOPBACK_IP_V4: IpAddr = IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1));
const LOOPBACK_IP_V6: IpAddr = IpAddr::V6(Ipv6Addr::new(0, 0, 0, 0, 0, 0, 0, 1));
const ALL_IP_V4:      IpAddr = IpAddr::V4(Ipv4Addr::new(0, 0, 0, 0));
const ALL_IP_V6:      IpAddr = IpAddr::V6(Ipv6Addr::new(0, 0, 0, 0, 0, 0, 0, 0));





#[derive(ValueEnum, Debug, PartialEq, Eq, Clone)]
pub enum AcceptPolicy {
    Loopback,
    Private,
    All
}



impl Display for AcceptPolicy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Loopback => write!(f, "loopback"),
            Self::Private  => write!(f, "private"),
            Self::All      => write!(f, "all")
        }
    }
}



impl AcceptPolicy {
    pub fn accept(&self, addr: &IpAddr) -> bool {
        match self {
            Self::Private  => is_private(addr),
            Self::Loopback => addr.is_loopback(),
            Self::All      => true,
        }
    }
}





fn is_private(addr: &IpAddr) -> bool {
    match addr {
        IpAddr::V4(ip4)
            => ip4.is_private(),
        IpAddr::V6(ip6)
            => ip6.to_ipv4().is_some_and(|i| i.is_private())
    }
}





/// Provide the content of stdin via a tcp listener
#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
struct Args {
    /// Content type of the data
    mime: String,


    /// Set the document uri
    #[arg(short, long, default_value_t = String::from(""))]
    uri: String,


    /// Auto open link once ready (via xdg-open)
    #[arg(short, long)]
    open: bool,


    /// Limit the number of allowed requests (0 for unlimited)
    #[arg(short, long, default_value_t = 1)]
    requests: usize,


    /// Use the following port (0 to find a free port)
    #[arg(short, long, default_value_t = 0)]
    port: u16,


    /// Do not require a key to access the data
    #[arg(long)]
    disable_key: bool,


    /// Only accept connections in give ip range
    #[arg(long, default_value_t = AcceptPolicy::Loopback)]
    accept: AcceptPolicy,
    

    /// Use IPv4
    #[arg(long)]
    ipv4: bool,


    /// Listen on all interfaces
    #[arg(long)]
    listen_all: bool,


    /// The exact ip address to listen on
    #[arg(long)]
    ip: Option<String>,
}



impl Args {
    fn ip_address(&self) -> Result<IpAddr, AddrParseError> {
        if let Some(ip) = &self.ip {
            ip.parse::<IpAddr>()

        } else {
            Ok(match (self.listen_all, self.ipv4) {
                (false, true ) => LOOPBACK_IP_V4,
                (false, false) => LOOPBACK_IP_V6,
                (true,  true ) => ALL_IP_V4,
                (true,  false) => ALL_IP_V6
            })
        }
    }

    fn socket_addr(&self) -> Result<SocketAddr, AddrParseError> {
        Ok(SocketAddr::new(
            self.ip_address()?,
            self.port
        ))
    }
}





fn read_input() -> io::Result<Vec<u8>> {
    let mut output = Vec::new();

    stdin().read_to_end(&mut output)?;

    Ok(output)
}





fn create_hash(data: &[u8]) -> String {
    let mut hasher = Sha3_256::new();
    hasher.update(data);

    BASE64_URL_SAFE_NO_PAD.encode(hasher.finalize().as_slice())
}





fn save_uri(uri: &str) -> String {
    if uri.starts_with('/') {
        uri.to_string()
    } else {
        format!("/{uri}")
    }
}





struct Server {
    data: Vec<u8>,
    mime: String,
    uri:  String,
    key:  Option<String>,
}



impl Server {
    fn new(data: Vec<u8>, mime: String, uri: &str, compute_hash: bool) -> Self {
        Self {
            key: if compute_hash {
                Some(create_hash(&data))
            } else {
                None
            },

            uri: save_uri(uri),

            data, mime
        }
    }

    fn good_uri(&self) -> String {
        if let Some(key) = &self.key {
            let path = percent_encode(&self.uri, &['/']);
            let key  = percent_encode(key, &[]);
            format!("{path}?key={key}")
        } else {
            self.uri.clone()
        }
    }
}



impl Http for Server {
    fn provide_data(&self, query: &HttpQuery) -> Result<(&[u8], &str), HttpStatus> {
        eprintln!("  |  Requested: {:?} {:?}", query.path(), query.params());

        if query.path() != &self.uri {
            return Err(HttpStatus::NotFound);
        }

        let good_key = self
            .key
            .as_ref()
            .is_none_or(|k| query.params().get("key") == Some(k));

        if good_key {
            Ok((&self.data, &self.mime))
        } else {
            Err(HttpStatus::Forbidden)
        }
    }
}





fn main() {
    let args = Args::parse();

    let input = match read_input() {
        Ok(input) => input,
        Err(io) => {
            eprintln!("ERROR: unable to read from stdin: {io}");
            return;
        }
    };

    let address = match args.socket_addr() {
        Ok(addr) => addr,
        Err(pe) => {
            eprintln!("ERROR: unable to parse address: {pe}");
            return;
        }
    };

    let listener = match TcpListener::bind(address) {
        Ok(list) => list,
        Err(io) => {
            eprintln!("ERROR: unable to bind tcp listener: {io}");
            return;
        }
    };

    let server = Server::new(
        input,
        args.mime.clone(),
        &args.uri,
        !args.disable_key
    );

    let local_address = match listener.local_addr() {
        Ok(addr) => addr,
        Err(io) => {
            eprintln!("ERROR: unable to obtain local ip address: {io}");
            return;
        }
    };

    let uri = format!("http://{local_address}{}", server.good_uri());
    println!("{uri}");

    if args.open {
        match Command::new("xdg-open").arg(uri).spawn() {
            Ok(_) => {},
            Err(io) => {
                eprintln!("ERROR: unable to launch xdg-open: {io}");
                return;
            }
        }
    }

    let mut requests = 0usize;
    for stream in listener.incoming() {
        eprintln!("Connection #{}:", requests + 1);

        let stream = match stream {
            Ok(stream) => stream,
            Err(io)    => {
                eprintln!("  ✘  Unable to connect to incoming stream: {io}");
                continue;
            }
        };

        match stream.peer_addr() {
            Err(io) => {
                eprintln!("  ✘  Unable to obtain peer address: {io}");
                continue;
            }
            Ok(addr) => {
                if args.accept.accept(&addr.ip()) {
                    eprintln!("  |  Connected to {addr}");
                } else {
                    eprintln!("  ✘  Connection to {addr} blocked");
                    continue;
                }
            }
        }

        match server.handle_stream(stream) {
            Ok(())  => eprintln!("  ✔  Closed"),
            Err(io) => eprintln!("  ✘  Error: {io}"),
        }

        requests += 1;

        if args.requests > 0 && requests >= args.requests {
            break;
        }
    }
}
