// Copyright (c) 2025 wolmibo
// SPDX-License-Identifier: MIT

use std::{
    collections::HashMap,
    fmt::Display,
    io::{
        self,
        BufRead, 
        BufReader,
        Read,
        Write
    },
    net::TcpStream,
    str::FromStr
};

use crate::percent_decode;





#[derive(Debug, PartialEq, Eq, Clone)]
pub enum HttpStatus {
    NotFound,
    OK,
    Forbidden,
    BadRequest,
}



impl Display for HttpStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::OK         => write!(f, "200 OK"),
            Self::BadRequest => write!(f, "400 Bad Request"),
            Self::Forbidden  => write!(f, "403 Forbidden"),
            Self::NotFound   => write!(f, "404 Not Found"),
        }
    }
}





#[derive(Debug)]
pub struct HttpQuery {
    path:   String,
    params: HashMap<String, String>,
}



impl HttpQuery {
    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn params(&self) -> &HashMap<String, String> {
        &self.params
    }
}



impl FromStr for HttpQuery {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let (path, pairs) = s
            .split_once('?')
            .unwrap_or((s, ""));

        let mut params = HashMap::new();

        for pair in pairs.split('&') {
            if let Some((key, value)) = pair.split_once('=') {
                params.insert(percent_decode(key)?, percent_decode(value)?);
            } else if !pair.is_empty() {
                params.insert(percent_decode(pair)?, String::new());
            }
        }

        Ok(Self {
            path: percent_decode(path)?,
            params
        })
    }
}





pub trait Http {
    fn provide_data(&self, query: &HttpQuery) -> Result<(&[u8], &str), HttpStatus>;
    

    fn handle_stream(&self, mut stream: TcpStream) -> io::Result<()> {
        let response = match get_uri_from_request(&mut stream) {
            Ok(request) => match request.parse::<HttpQuery>() {
                Ok(query) => {
                    self.provide_data(&query)
                        .map_err(|e|(e.clone(), format!("unable to provide data: {e}")))
                },
                Err(err)
                    => Err((HttpStatus::BadRequest,
                            format!("unable to parse query: {err}"))),
            },
            Err(err)
                => Err((HttpStatus::BadRequest,
                        format!("unable to parse http request: {err}"))),
        };

        match response {
            Ok((data, content_type))
                => send_content(&mut stream, &data, &content_type, HttpStatus::OK),

            Err((err, mut msg)) => {
                match send_error(&mut stream, err) {
                    Ok(()) => {},
                    Err(e) => msg.push_str(&format!(" and unable to respond: {e}")),
                }
                Err(io::Error::other(msg))
            }
        }
    }

}



fn get_uri_from_request<R: Read>(stream: &mut R) -> io::Result<String> {
    let buf = BufReader::new(stream);

    let mut lines = buf.lines();

    let err = String::from("malformed http request");

    let first_line = lines
        .next()
        .ok_or(io::Error::other(err.clone()))??;

    let request = first_line
        .strip_prefix("GET ")
        .ok_or(io::Error::other(err.clone()))?;

    let path = request
        .rsplit_once(' ') 
        .map(|(p, _)|p)
        .unwrap_or(request)
        .to_string();

    lines.map(|result| result.unwrap())
        .take_while(|line| !line.is_empty())
        .count();

    Ok(path)
}



fn send_content<W: Write>(
    writer:       &mut W,
    data:         &[u8],
    content_type: &str,
    status:       HttpStatus
) -> io::Result<()> {

    write!(writer, "HTTP/1.1 {status}\r\n")?;
    write!(writer, "Content-Type: {content_type}\r\n")?;
    write!(writer, "Content-Length: {}\r\n", data.len())?;
    write!(writer, "Connection: close\r\n")?;
    write!(writer, "\r\n")?;

    writer.write_all(data)
}



fn send_error<W: Write>(writer: &mut W, status: HttpStatus) -> io::Result<()> {
    let message = format!("<!DOCTYPE html>
        <html>
        <head>
        <title>{status}</title>
        </head>
        <body>
        <h1>{status}</h1>
        </body>
        </html>")
        .into_bytes();

    send_content(writer, &message, "text/html", status)
}
