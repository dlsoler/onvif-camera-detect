
#[derive(Debug, Clone)]
pub struct Camera {
    pub address: String,
    pub endpoint: String,
    pub xaddrs: Vec<String>,
    pub types: Vec<String>,
    pub scopes: Vec<String>,
}

impl Camera {
    pub fn manufacturer(&self) -> Option<&str> {
        self.scopes
            .iter()
            .find_map(|scope| scope.strip_prefix("onvif://www.onvif.org/name/"))
    }

    pub fn model(&self) -> Option<&str> {
        self.scopes
            .iter()
            .find_map(|scope| scope.strip_prefix("onvif://www.onvif.org/hardware/"))
    }
}
