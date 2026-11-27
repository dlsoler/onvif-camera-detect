use std::net::IpAddr;

use oxvif::{
    OnvifError, OnvifSession,
    media_workflow::{MediaSelection, MediaService},
};
use url::Url;

use crate::camera::Camera;

type SnapshotResult = Vec<(String, Result<String, String>)>;

fn device_endpoint(camera: &Camera) -> Result<&str, String> {
    let address: IpAddr = camera
        .address
        .parse()
        .map_err(|error| format!("Dirección de cámara inválida: {error}"))?;

    camera
        .xaddrs
        .iter()
        .find(|xaddr| {
            let Ok(url) = Url::parse(xaddr) else {
                return false;
            };
            matches!(url.scheme(), "http" | "https")
                && url.username().is_empty()
                && url.password().is_none()
                && url.host_str().and_then(|host| host.parse::<IpAddr>().ok()) == Some(address)
        })
        .map(String::as_str)
        .ok_or_else(|| format!("No hay un XAddr HTTP(S) para la dirección de la cámara {address}"))
}

pub async fn snapshot_urls(
    camera: &Camera,
    credentials: Option<(&str, &str)>,
) -> Result<SnapshotResult, String> {
    let endpoint = device_endpoint(camera)?;
    let mut builder = OnvifSession::builder(endpoint);
    if let Some((username, password)) = credentials {
        builder = builder
            .with_credentials(username, password)
            .with_auto_clock_sync();
    }

    let session = builder.build().await.map_err(|error| error.to_string())?;
    snapshot_urls_for_session(&session).await
}

async fn snapshot_urls_for_session(session: &OnvifSession) -> Result<SnapshotResult, String> {
    let mut catalogue = session
        .media_catalogue(MediaSelection::Auto)
        .await
        .map_err(|error| error.cause.to_string())?;
    let mut results = Vec::new();

    loop {
        let mut unsupported = 0;
        for profile in &catalogue.profiles {
            let result = session.media_snapshot_uri(&profile.handle()).await;
            if matches!(&result, Err(OnvifError::Soap(error)) if error.action_not_supported()) {
                unsupported += 1;
            }
            results.push((
                format!("{:?}/{}", catalogue.service, profile.token()),
                result
                    .map(|uri| uri.uri().to_string())
                    .map_err(|error| error.to_string()),
            ));
        }

        if catalogue.service != MediaService::Media2
            || unsupported != catalogue.profiles.len()
            || session.capabilities().media.url.is_none()
        {
            break;
        }
        catalogue = session
            .media_catalogue(MediaSelection::Media1)
            .await
            .map_err(|error| error.cause.to_string())?;
    }
    Ok(results)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use async_trait::async_trait;
    use oxvif::{
        mock::MockTransport,
        transport::{Transport, TransportError},
    };

    use super::*;

    fn camera(xaddrs: &[&str]) -> Camera {
        Camera {
            address: "192.168.1.9".into(),
            endpoint: "uuid:camera".into(),
            xaddrs: xaddrs.iter().map(|value| value.to_string()).collect(),
            types: Vec::new(),
            scopes: Vec::new(),
        }
    }

    #[test]
    fn only_uses_http_endpoints_on_the_camera_address() {
        let camera = camera(&[
            "http://192.168.1.10/onvif/device_service",
            "http://user:password@192.168.1.9/device",
            "http://192.168.1.9/onvif/device_service",
        ]);
        assert_eq!(
            device_endpoint(&camera).unwrap(),
            "http://192.168.1.9/onvif/device_service"
        );
        assert!(device_endpoint(&self::camera(&["http://example.com/device"])).is_err());
    }

    #[tokio::test]
    async fn retrieves_snapshots_with_authenticated_session() {
        let transport = Arc::new(MockTransport::new().with_auth());
        let session = OnvifSession::builder("http://mock/onvif/device_service")
            .with_transport(transport)
            .with_credentials("admin", "admin")
            .with_auto_clock_sync()
            .build()
            .await
            .unwrap();

        let results = snapshot_urls_for_session(&session).await.unwrap();
        assert!(results.len() >= 2);
        assert!(
            results
                .iter()
                .all(|(_, result)| { result.as_deref() == Ok("http://mock/mock/snapshot.jpg") })
        );
    }

    #[tokio::test]
    async fn reports_snapshot_fault_without_discarding_other_profiles() {
        let transport = Arc::new(MockTransport::new());
        let session = OnvifSession::builder("http://mock/onvif/device_service")
            .with_transport(transport.clone())
            .build()
            .await
            .unwrap();
        transport.inject_fault("GetSnapshotUri", "ter:ActionNotSupported", "unsupported");

        let results = snapshot_urls_for_session(&session).await.unwrap();
        assert!(results[0].1.is_err());
        assert!(results.iter().skip(1).any(|(_, result)| result.is_ok()));
    }

    #[tokio::test]
    async fn falls_back_to_media1_when_media2_snapshots_are_unsupported() {
        struct NoMedia2Snapshot(MockTransport);

        #[async_trait]
        impl Transport for NoMedia2Snapshot {
            async fn soap_post(
                &self,
                url: &str,
                action: &str,
                body: String,
            ) -> Result<String, TransportError> {
                if action.ends_with("ver20/media/wsdl/GetSnapshotUri") {
                    return Ok(r#"<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope" xmlns:ter="http://www.onvif.org/ver10/error"><s:Body><s:Fault><s:Code><s:Value>s:Sender</s:Value><s:Subcode><s:Value>ter:ActionNotSupported</s:Value></s:Subcode></s:Code><s:Reason><s:Text>Unsupported</s:Text></s:Reason></s:Fault></s:Body></s:Envelope>"#.into());
                }
                self.0.soap_post(url, action, body).await
            }
        }

        let session = OnvifSession::builder("http://mock/onvif/device_service")
            .with_transport(Arc::new(NoMedia2Snapshot(MockTransport::new())))
            .build()
            .await
            .unwrap();
        let catalogue = session.media_catalogue(MediaSelection::Auto).await.unwrap();
        assert_eq!(catalogue.service, MediaService::Media2);

        let results = snapshot_urls_for_session(&session).await.unwrap();
        assert!(
            results
                .iter()
                .any(|(profile, result)| { profile.starts_with("Media1/") && result.is_ok() })
        );
    }
}
