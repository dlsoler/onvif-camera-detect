
use std::collections::HashMap;
use std::net::{SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

use quick_xml::events::Event;
use quick_xml::Reader;
use quick_xml::XmlVersion;

use crate::camera::Camera;

pub fn parse_probe_match(
    xml: &str,
    source: SocketAddr,
) -> Result<Option<Camera>, Box<dyn std::error::Error>> {
    let mut reader = Reader::from_str(xml);

    reader.config_mut().trim_text(true);

    let mut camera = Camera {
        address: source.ip().to_string(),
        endpoint: String::new(),
        xaddrs: Vec::new(),
        types: Vec::new(),
        scopes: Vec::new(),
    };

    let mut current_field = String::new();
    let mut in_endpoint_reference = false;
    let mut in_probe_match = false;

    loop {
        match reader.read_event()? {
            Event::Start(event) => {
                let name = event.local_name().as_ref().to_string();

                match name.as_str() {
                    "ProbeMatch" => {
                        in_probe_match = true;
                    }

                    "EndpointReference" => {
                        in_endpoint_reference = true;
                    }

                    "Address" if in_endpoint_reference => {
                        current_field = "endpoint".to_string();
                    }

                    "Types" if in_probe_match => {
                        current_field = "types".to_string();
                    }

                    "Scopes" if in_probe_match => {
                        current_field = "scopes".to_string();
                    }

                    "XAddrs" if in_probe_match => {
                        current_field = "xaddrs".to_string();
                    }

                    _ => {}
                }
            }

            Event::Text(event) => {
                if !current_field.is_empty() {
                    let value = event.xml_content(XmlVersion::Explicit1_0);

                    match current_field.as_str() {
                        "endpoint" => {
                            camera.endpoint.push_str(&value);
                        }

                        "types" => {
                            camera.types.extend(
                                value.split_whitespace().map(str::to_string)
                            );
                        }

                        "scopes" => {
                            camera.scopes.extend(
                                value.split_whitespace().map(str::to_string)
                            );
                        }

                        "xaddrs" => {
                            camera.xaddrs.extend(
                                value.split_whitespace().map(str::to_string)
                            );
                        }

                        _ => {}
                    }
                }
            }

            Event::End(event) => {
                let name = event.local_name().as_ref().to_string();

                match name.as_str() {
                    "Address" | "Types" | "Scopes" | "XAddrs" => {
                        current_field.clear();
                    }

                    "EndpointReference" => {
                        in_endpoint_reference = false;
                    }

                    "ProbeMatch" => {
                        in_probe_match = false;
                    }

                    _ => {}
                }
            }

            Event::Eof => break,

            _ => {}
        }
    }

    // Descartar respuestas sin información suficiente.
    if camera.endpoint.is_empty() || camera.xaddrs.is_empty() {
        return Ok(None);
    }

    Ok(Some(camera))
}

pub fn discover(
    socket: &UdpSocket,
    timeout: Duration,
) -> std::io::Result<HashMap<String, Camera>> {
    let mut cameras = HashMap::new();
    let mut buffer = [0u8; 16384];

    let start = Instant::now();

    while start.elapsed() < timeout {
        match socket.recv_from(&mut buffer) {
            Ok((size, source)) => {
                let xml = String::from_utf8_lossy(&buffer[..size]);

                match parse_probe_match(&xml, source) {
                    Ok(Some(camera)) => {
                        let key = camera.endpoint.clone();

                        cameras.entry(key).or_insert(camera);
                    }

                    Ok(None) => {}

                    Err(error) => {
                        eprintln!("Error parseando respuesta: {error}");
                    }
                }
            }

            Err(error)
                if error.kind() == std::io::ErrorKind::WouldBlock
                    || error.kind() == std::io::ErrorKind::TimedOut =>
            {
                continue;
            }

            Err(error) => return Err(error),
        }
    }

    Ok(cameras)
}
