//! The egress policy the application asks before it connects anywhere, and the routes
//! (proxies, SSH tunnels) its connections go through.
use super::*;
use nexo_domain::text;

#[async_trait]
impl nexo_application::ports::NetworkPolicy for Engine {
    async fn check_destination(&self, host: &str, port: u16) -> Result<()> {
        self.egress
            .resolve(host, port, &self.mocks.ports())
            .await
            .map(|_| ())
    }
    async fn resolve_destination(
        &self,
        host: &str,
        port: u16,
    ) -> Result<Vec<std::net::SocketAddr>> {
        self.egress.resolve(host, port, &self.mocks.ports()).await
    }
    fn restrictive(&self) -> bool {
        matches!(self.egress, Policy::DenyPrivate { .. })
    }
    async fn socks_proxy(
        &self,
        route: &nexo_application::ports::ConnectionRoute,
    ) -> Result<Option<nexo_application::ports::SocksProxy>> {
        let route =
            crate::route::Route::with_profiles(&json!({"route": route.route}), &route.profiles)?;
        crate::route::Dialer::new(route, self.egress.clone(), self.mocks.ports())
            .socks_proxy()
            .await
    }
    async fn check_routed_destination(&self, host: &str, port: u16) -> Result<()> {
        self.egress
            .check_remote(host, port, &self.mocks.ports())
            .await
    }
    async fn forward(
        &self,
        route: &nexo_application::ports::ConnectionRoute,
        host: &str,
        port: u16,
    ) -> Result<nexo_application::ports::Forwarded> {
        let route =
            crate::route::Route::with_profiles(&json!({"route": route.route}), &route.profiles)?;
        match route {
            crate::route::Route::Direct => {
                return Err(Error::Validation(text!(
                    "This connection goes straight to its server: there is nothing to forward"
                )));
            }
            crate::route::Route::Http { .. } => {
                return Err(Error::Validation(text!(
                    "This connection cannot go through an HTTP proxy: choose a SOCKS5 proxy or an SSH tunnel"
                )));
            }
            _ => {}
        }
        let dialer = crate::route::Dialer::new(route, self.egress.clone(), self.mocks.ports());
        let forward = crate::route::forward::open(dialer, host.to_string(), port).await?;
        Ok(nexo_application::ports::Forwarded {
            address: forward.address,
            open: Box::new(forward),
        })
    }
}
