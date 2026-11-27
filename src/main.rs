mod camera;
mod discovery;
mod snapshot;

use std::io::{self, Write};
use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket};
use std::time::Duration;

use camera::Camera;
use discovery::discover;

const WIFI_IP: Ipv4Addr = Ipv4Addr::new(192, 168, 1, 8);
const MULTICAST_ADDR: &str = "239.255.255.250:3702";

fn create_probe(filter: bool, id: &str) -> String {
    let types = if filter {
        "<wsd:Types>dn:NetworkVideoTransmitter</wsd:Types>"
    } else {
        ""
    };

    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<soap:Envelope
 xmlns:soap="http://www.w3.org/2003/05/soap-envelope"
 xmlns:wsa="http://schemas.xmlsoap.org/ws/2004/08/addressing"
 xmlns:wsd="http://schemas.xmlsoap.org/ws/2005/04/discovery"
 xmlns:dn="http://www.onvif.org/ver10/network/wsdl">
 <soap:Header>
  <wsa:MessageID>{id}</wsa:MessageID>
  <wsa:To>urn:schemas-xmlsoap-org:ws:2005:04:discovery</wsa:To>
  <wsa:Action>http://schemas.xmlsoap.org/ws/2005/04/discovery/Probe</wsa:Action>
 </soap:Header>
 <soap:Body>
  <wsd:Probe>{types}</wsd:Probe>
 </soap:Body>
</soap:Envelope>"#
    )
}

fn print_camera(camera: &Camera) {
    println!("IP:         {}", camera.address);
    println!("Endpoint:   {}", camera.endpoint);

    println!(
        "Fabricante: {}",
        camera.manufacturer().unwrap_or("Desconocido")
    );

    println!("Modelo:     {}", camera.model().unwrap_or("Desconocido"));

    println!("XAddrs:");

    for xaddr in &camera.xaddrs {
        println!("  {}", xaddr);
    }

    println!();
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let socket = UdpSocket::bind(SocketAddrV4::new(WIFI_IP, 0))?;

    socket.set_multicast_ttl_v4(1)?;
    socket.set_read_timeout(Some(Duration::from_millis(500)))?;

    for (index, filter) in [true, false].iter().enumerate() {
        let id = format!("urn:uuid:{:032x}", index + 1);
        let probe = create_probe(*filter, &id);

        socket.send_to(probe.as_bytes(), MULTICAST_ADDR)?;
    }

    println!("Buscando cámaras ONVIF...\n");

    let cameras = discover(&socket, Duration::from_secs(10))?;

    println!("Cámaras encontradas: {}\n", cameras.len());

    for camera in cameras.values() {
        print_camera(camera);

        print!(
            "Usuario ONVIF para {} (Enter para anónimo): ",
            camera.address
        );
        io::stdout().flush()?;
        let mut username = String::new();
        if io::stdin().read_line(&mut username)? == 0 {
            return Err("No se pudo leer el usuario ONVIF".into());
        }
        let username = username.trim_end_matches(['\r', '\n']);
        let credentials = if username.is_empty() {
            None
        } else {
            let password = rpassword::prompt_password("Contraseña ONVIF: ")?;
            Some((username, password))
        };

        match snapshot::snapshot_urls(camera, credentials.as_ref().map(|(u, p)| (*u, p.as_str())))
            .await
        {
            Ok(results) => {
                if results.is_empty() {
                    println!("No se encontraron perfiles de medios para consultar imágenes.");
                }
                for (profile, result) in results {
                    match result {
                        Ok(uri) => println!("Imagen ({profile}): {uri}"),
                        Err(error) => {
                            eprintln!("No se pudo obtener la URL de imagen para {profile}: {error}")
                        }
                    }
                }
            }
            Err(error) => eprintln!("No se pudo consultar la URL de imagen: {error}"),
        }
        println!();
    }

    Ok(())
}
