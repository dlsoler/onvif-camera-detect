# onvif-camera-detect

Busca cámaras ONVIF por WS-Discovery y consulta la URL de imagen fija
(`GetSnapshotUri`) para cada perfil de medios disponible.

```sh
cargo run
```

Para cada cámara, ingresá el usuario ONVIF y la contraseña cuando se soliciten.
La contraseña se lee sin mostrarla en la terminal y no se guarda. Dejá el
usuario vacío para intentar la consulta sin autenticación. La URL devuelta
puede requerir autenticación adicional para descargar la imagen y puede tener
una validez limitada. Los errores de autenticación o de consulta se muestran
por separado; no significan necesariamente que la cámara carezca de la función.

La IP local de Wi-Fi se configura actualmente en `WIFI_IP` en `src/main.rs`.
El descubrimiento requiere permitir las respuestas UDP al puerto temporal
local. Para proteger las credenciales, solo se consultan direcciones de
dispositivo cuyo host sea la IP de origen anunciada por la cámara, y los
servicios de medios deben pertenecer al mismo origen. Las cámaras que anuncien
un nombre DNS o un origen diferente necesitan ajustar su configuración.

Se usan WS-Security UsernameToken y HTTP Digest; la URL HTTP de una cámara no
cifra el tráfico. Usá HTTPS cuando esté disponible y una red de confianza.