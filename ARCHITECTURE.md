# Cómo está organizado el servidor

Este proyecto es tu código, Amanda. Lo que cambió es dónde vive cada parte y la base de datos (ahora Postgres). Tus funciones son las mismas, con los mismos nombres y la misma lógica; al final está la lista exacta de lo que se tuvo que tocar en ellas.

## Carpetas

```text
Cargo.toml                    # workspace: lista los crates y sus dependencias compartidas
rustfmt.toml                  # formato: tabuladores (tab_spaces = 2), ancho 120
crates/cuentas-api/
├── Cargo.toml                # dependencias de este crate
├── openapi.json              # contrato de las rutas de la app, generado (no se edita a mano, no se publica)
├── migrations/               # el esquema de la base, en SQL, en orden (0001_, 0002_, …)
├── seeds/                    # datos de ejemplo en SQL; se pueden correr muchas veces
├── src/
│   ├── main.rs               # arranca el servidor; casi no tiene lógica
│   ├── bin/openapi.rs        # escribe openapi.json
│   ├── lib.rs                # declara los módulos
│   ├── config.rs             # variables de entorno (y tu cargar_env para .env) y AppState de la app
│   ├── app.rs                # arma la base, Pey y DynamoDB a partir de la configuración
│   ├── docs.rs               # documento OpenAPI de las rutas de la app (utoipa)
│   ├── error.rs              # tu ApiError, y AppError ({ code, message }) para las rutas de la app
│   ├── middleware/auth.rs    # tu ControlAcceso, contraseñas y tokens
│   ├── models/
│   │   ├── entities/         # una tabla por archivo (antes entity.rs)
│   │   └── dto/              # formas JSON de la app, un archivo por recurso
│   ├── services/             # reglas y SQL por tema (antes db.rs)
│   │   ├── esquema.rs        # conectar, migraciones, sembrar y contraseñas iniciales
│   │   ├── sesiones.rs       # crear cuenta, entrar, sesiones
│   │   ├── cuentas.rs        # resumen de /cuenta
│   │   ├── talleres.rs       # talleres, horarios
│   │   ├── alumnos.rs        # alumnos de la cuenta
│   │   ├── pagos.rs          # pagos de la cuenta
│   │   ├── reportes.rs       # ingresos
│   │   ├── comun.rs          # constantes y ayudas compartidas
│   │   ├── acceso.rs         # login de la app (usuario y contraseña del tallerista con Basic)
│   │   ├── cobros/           # cobros de la app sobre tu tabla pagos, y la revisión de pendientes con Pey (nuevo)
│   │   ├── pey/              # cliente de Pey: simulado y real, y la firma de sus avisos (nuevo)
│   │   └── eventos/          # lo que tu esquema no guarda de cada cobro, en DynamoDB (nuevo)
│   ├── routes/               # rutas HTTP: una carpeta por recurso, un archivo por ruta (antes handlers.rs)
│   │   ├── mod.rs            # páginas en la raíz y todo lo JSON bajo /v1
│   │   ├── acceso/           # /, /entrar, /crear, /salir
│   │   ├── cuenta/           # /cuenta, con datos/, taller/, horario/, alumno/ y pago/ adentro
│   │   ├── alumnos/          # /v1/alumnos (y igual talleristas/, talleres/, nfc/, anuales/,
│   │   │   ├── mod.rs        #   inscripciones/, pagos/): registra el recurso y guarda lo compartido
│   │   │   ├── _listar.rs    # GET /v1/alumnos
│   │   │   ├── _crear.rs     # POST /v1/alumnos
│   │   │   ├── _cambiar.rs   # PUT /v1/alumnos/{id}
│   │   │   ├── _borrar.rs    # DELETE /v1/alumnos/{id}
│   │   │   ├── _agregar_navegador.rs, _cambiar_navegador.rs, _borrar_navegador.rs
│   │   │   └── _ver.rs, _quitar_foto.rs, _tarjeta.rs, _unirse.rs   # rutas de la app
│   │   ├── talleres/         # también _ver, _alumnos, _cobros, _solicitudes, _codigo_*, _inscribir_alumno, _aprobar, _baja
│   │   ├── pagos/            # también _cobrar (POST /v1/pagos/cobrar) y _ver (GET /v1/pagos/{id})
│   │   ├── sesion/           # POST /v1/sesion: la app entra con usuario y contraseña
│   │   ├── salud/            # GET /v1/salud
│   │   ├── webhooks/         # POST /v1/webhooks/pey: Pey avisa que llegó un pago
│   │   ├── reportes/         # /v1/resumen, /v1/cuotas, /v1/ingresos
│   │   ├── comun.rs          # html(), exigir_*(), eliminar(), Credenciales, id() y otras ayudas
│   │   └── tests.rs          # tus pruebas
│   └── web/pagina.rs         # tu HTML
└── tests/                    # pruebas de las rutas de la app y del modo real de Pey
```

## Las rutas: páginas en la raíz, JSON bajo `/v1`

- **Páginas** (HTML y sus formularios): `/`, `/entrar`, `/crear`, `/salir`, `/cuenta` y `/cuenta/...`.
- **Todo lo JSON** vive bajo `/v1`: tus rutas de administración (`/v1/alumnos`, `/v1/talleres`, `/v1/pagos`, `/v1/resumen`, …) y las de la app. Toda la API es la versión 1, por eso no hay una carpeta aparte: las acciones de la app están en los mismos recursos que las tuyas (por ejemplo, `routes/talleres/_alumnos.rs` es `GET /v1/talleres/{id}/alumnos`).
- **Quién puede entrar** (`middleware/auth.rs`):
  - páginas públicas y `/v1/salud`, `/v1/sesion` y `/v1/webhooks/pey`: cualquiera (el aviso de Pey trae su firma, y la sesión revisa el login por sí misma);
  - `/cuenta/...`: la cookie `sesion`;
  - las rutas de la app (la lista está en `es_de_la_app`): el usuario y la contraseña del tallerista con Basic;
  - el resto de `/v1`: el usuario de administración.

## El camino de una petición

1. **`middleware/auth.rs`** revisa quién pide, según la lista de arriba. Si no puede pasar, responde 401 aquí mismo.
2. **`routes/<recurso>/_<accion>.rs`** recibe la petición, valida los datos (`exigir_texto`, `exigir_monto`, …) y llama a un servicio. Cada archivo empieza con la ruta que atiende (`//! GET /v1/alumnos`).
3. **`services/<tema>.rs`** aplica las reglas y habla con Postgres.
4. **`models/entities/<tabla>.rs`** describe cada tabla para SeaORM; **`models/dto/`** describe el JSON que sale hacia la app.

Por ejemplo, `GET /cuenta` pasa por `ControlAcceso` (busca la sesión), llega a `routes/cuenta/_ver.rs` (`cuenta`), que llama a `services::cuenta` en `services/cuentas.rs`.

### Cómo se registra un recurso

El `mod.rs` de cada carpeta declara sus archivos (`mod _listar;`), trae cada función (`use _listar::listar_alumnos;`) y tiene un `config` que monta el recurso bajo su prefijo:

```rust
pub fn config(cfg: &mut web::ServiceConfig) {
	cfg.service(web::scope("/alumnos").service(listar_alumnos).service(crear_alumno) /* … */);
}
```

`routes/mod.rs` llama a ese `config` dentro de `web::scope("/v1")`. Por eso dentro de la carpeta las rutas son relativas: `#[get("")]` es `GET /v1/alumnos` y `#[put("/{id}")]` es `PUT /v1/alumnos/{id}`. Las rutas fijas (`/agregar`, `/borrar`, `/cobrar`) se registran antes que las de `/{id}` con el mismo método. Lo que comparten varias rutas (las estructuras `NuevoAlumno`, `guardar_alumno`, …) se queda en el `mod.rs`, y los archivos hijos lo ven aunque no sea público.

Las rutas usan los servicios como `db::...` (`use crate::services as db;`), igual que antes.

## La base de datos: migraciones y datos de ejemplo

- **`migrations/`**: el esquema en SQL que se puede leer de corrido. `0001_esquema.sql` es tu esquema traducido a Postgres (mismos nombres, `CHECK`, `UNIQUE` y llaves foráneas); `0002_funciones_de_fecha.sql` tiene `ahora_texto()`, `periodo_actual()` y `anio_actual()`, que reemplazan a `datetime('now')` y `strftime(...)` de SQLite con el mismo formato; `0003_pagos_por_periodo.sql` agrega un índice que usa la app. `0004_contactos_solicitudes_codigos.sql` agrega tablas nuevas para lo que la app necesita y tu esquema aún no guardaba (tus tablas no cambian): `alumnos_contacto` (WhatsApp), `ayudantes` (quién paga por el alumno y recibe el aviso de CoDi), `fotos_alumno` (la foto solo con el registro de quién dio permiso), `solicitudes` (personas que piden lugar, `pending` o `waitlist`) y `codigos_inscripcion`. Su lógica vive en `services/contactos.rs`. Al arrancar, el servidor aplica las que falten (`sqlx::migrate!`, que las mete en el binario al compilar) y anota cuáles ya corrió en `_sqlx_migrations`.
- **Para cambiar el esquema**, nunca edites una migración que ya corrió: agrega un archivo nuevo con el siguiente número, por ejemplo `migrations/0004_telefono_de_alumnos.sql` con `ALTER TABLE alumnos ADD COLUMN telefono TEXT;`, y su campo en `models/entities/alumno.rs`.
- **`seeds/`**: datos de ejemplo en SQL. Corren al arrancar solo con `SEED=1`; usan `ON CONFLICT DO NOTHING`, así que repetirlos no duplica nada. `0001_ejemplo_amanda.sql` son tus talleres, alumnos y pagos de ejemplo; `0002_demo_app.sql` es la demo de la app (María González y su Taller de tejido), solo si hay `DEMO_USUARIO` y `DEMO_CLAVE`.
- **Contraseñas**: lo único que se siembra en código (`services/esquema.rs`), porque necesitan argon2. La de `admin` llega por `ADMIN_CLAVE`; sin esa variable no se crea la cuenta de administración.

## Dónde agregar cosas

- **Una tabla o columna nueva:** una migración nueva en `migrations/` y su archivo en `models/entities/`.
- **Datos de ejemplo:** en un archivo de `seeds/`, siempre con `ON CONFLICT DO NOTHING` (o `WHERE NOT EXISTS`).
- **Una regla nueva:** una función en el servicio de su tema, o un archivo nuevo en `services/` si es otro tema.
- **Una ruta nueva:** un archivo `_<accion>.rs` en la carpeta de su recurso, con `mod` y `use` en su `mod.rs` y `.service(...)` en su `config`. Un recurso nuevo es una carpeta nueva con su `config`, llamada desde `routes/mod.rs`. Si es pública o de la app, agrégala a `es_publica` o `es_de_la_app` en `middleware/auth.rs`.
- **Una ruta nueva de la app:** además lleva `#[utoipa::path(...)]` y va en el `ApiDoc` de su recurso; luego corre `cargo run --bin openapi` para actualizar `openapi.json`.
- **Una prueba:** las de tus rutas en `routes/tests.rs`; las de la app en `tests/`. Cada prueba crea su propia base en el Postgres de `TEST_DATABASE_URL` (`services::base_de_prueba()`).

## Lo nuevo para la app y Pey

- **Rutas de la app** (`docs/api.md` en el repositorio de la app): usan tus tablas. Cada cobro es una fila de `pagos` (canal `boton` para CoDi, `panel` para efectivo), con `num_ref` de 7 dígitos como pide Pey, y el folio es `A-` más el id.
- **`services/pey/`** crea el código QR de CoDi y lee si ya se pagó. Con `PEY_MODE=simulate` no llama a nadie y el pago se completa a los 4 segundos. Con `PEY_MODE=live` usa la llave guardada en AWS Secrets Manager. La documentación de Pey está en <https://docs.pey.mx>.
- **Si el aviso de Pey no llega** (`services/cobros/conciliacion.rs`): cada minuto, el servidor le pregunta a Pey por los cobros CoDi que siguen pendientes. Pregunta en cada vuelta durante la primera media hora; después, cada 15 minutos. Deja de preguntar a los 30 minutos si fue un aviso al teléfono del familiar (vence a los 6 minutos) y a los 7 días si fue un QR (nuestros QR no vencen). Solo revisa los cobros que hizo la app; los pagos que capturas en tus páginas de administración no existen en Pey. `PEY_RECONCILE_EVERY` cambia los segundos entre vueltas, y `0` la apaga. Además, cuando la app abre un cobro pendiente, se le pregunta a Pey en ese momento.
- **Cuentas desde la app** (`services/registro.rs`, `routes/cuenta_app/`): `POST /v1/cuenta` crea a la tallerista con su primer taller en una sola transacción (sin login; `409 username-taken` si el usuario ya existe). `DELETE /v1/cuenta`, con su login, borra su cuenta, sus talleres con horarios, cuotas, inscripciones y pagos, sus sesiones y dispositivos NFC, y a las personas que solo estaban en sus talleres; quien también está en el taller de alguien más se queda. Apple pide que una app que crea cuentas también deje borrarlas desde la app (guía 5.1.1(v)).
- **Quién cobra con dinero real** (`services/cobros/aprobacion.rs`, tabla `cobros_reales`): cualquiera puede crear una cuenta en `/crear`, pero con Pey en modo real solo las cuentas aprobadas por el equipo pueden crear cobros CoDi (QR o aviso al familiar); las demás reciben `403 charges-not-approved` y pueden anotar efectivo. La cuenta de la demo se aprueba al sembrar. Se administra con `GET /v1/talleristas/cobros-reales`, `PUT` y `DELETE /v1/talleristas/{id}/cobros-reales` (login de administración).
- **`services/eventos/`** guarda en DynamoDB el texto del QR y los avisos (webhooks) de Pey que ya se procesaron, para no marcar un pago dos veces.
- **`PEY_AMOUNT_OVERRIDE`** (por ahora `1`): el equipo prueba con dinero real, así que todo cobro vale ese monto. Se aplica desde el origen: las opciones de cobro, la cuota del taller que ve la app, el monto guardado en `pagos.monto_mxn` y lo que se le pide a Pey. Sin la variable, todo usa los montos reales.
- **`openapi.json`** describe las rutas de la app. Sale de los `#[utoipa::path]` de cada ruta al compilar; la API no lo publica. La CI falla si el archivo no está al día.

## Comandos

```bash
docker compose up postgres dynamodb dynamodb-init -d   # Postgres y DynamoDB locales
cargo run -p cuentas-api            # servidor en http://127.0.0.1:8080 (variables en .env, ver .env.example)
cargo test                          # todas las pruebas (necesitan el Postgres de arriba)
cargo fmt --all && cargo clippy --all-targets -- -D warnings   # formato con tabuladores (rustfmt.toml)
cargo run --bin openapi             # vuelve a escribir openapi.json
docker compose up --build           # todo junto: servidor + Postgres + DynamoDB
```

## Lo que se tocó en tu código para Postgres

Cambios mínimos, uno por uno:

1. En todas tus consultas SQL, `DbBackend::Sqlite` pasó a `DbBackend::Postgres` y los `?` a `$1`, `$2`, … (Postgres numera los parámetros). Archivos: `services/alumnos.rs`, `comun.rs`, `cuentas.rs`, `pagos.rs`, `reportes.rs`, `sesiones.rs`, `talleres.rs`.
2. Las funciones de fecha de SQLite pasaron a las de `migrations/0002_funciones_de_fecha.sql`, con el mismo formato: `datetime('now')` → `ahora_texto()`, `datetime('now', '+12 hours')` → `ahora_texto(INTERVAL '12 hours')`, `strftime('%Y-%m', 'now')` → `periodo_actual()`, `CAST(strftime('%Y', 'now') AS INTEGER)` → `anio_actual()`.
3. `services/esquema.rs`: `SCHEMA`, `SEED` y `HORARIOS` se fueron a `migrations/0001_esquema.sql` y `seeds/0001_ejemplo_amanda.sql`. `preparar`, `tiene_columna` y `ejecutar_lote` ya no hacen falta (las columnas nuevas de `talleristas` vienen en la tabla). `conectar` ahora abre Postgres y aplica las migraciones; sembrar es `sembrar`.
4. `asegurar_accesos` recibe la contraseña de `admin` en vez de leer la constante `ADMIN_CLAVE`, que se quitó del código: ahora llega por la variable `ADMIN_CLAVE`.
5. `error.rs` (`ApiError::db`): además de las palabras de SQLite (`FOREIGN KEY`, `UNIQUE`, `CHECK`) reconoce las de Postgres (`foreign key`, `duplicate key`, `check constraint`), así que tus mensajes para la persona son los mismos.
6. La vista `ingresos_tallerista` suma con `::INTEGER`, porque en Postgres `SUM` de enteros devuelve BIGINT y tu `Ingreso` lo lee como `i32`.
7. Tus pruebas (`routes/tests.rs`) usan `db::base_de_prueba()` en vez de un archivo SQLite temporal, y llaman a `/v1/resumen` y `/v1/alumnos`.

Para comprobar que nada más cambió, se corrieron las mismas 25 peticiones a tus rutas contra la versión anterior (SQLite) y contra esta (Postgres, con las rutas JSON bajo `/v1`): las respuestas son idénticas.

## Ideas para seguir aprendiendo

- Las contraseñas de tus cuatro talleristas de ejemplo (`ACCESOS` en `services/esquema.rs`) siguen escritas en el código. Están bien para pruebas; para producción conviene crearlas desde la página `/crear`.
- `/cuenta/entrar?usuario=&clave=` manda la contraseña en la URL, que queda guardada en historiales y registros. Mejor usar el formulario (`POST /entrar`) o un encabezado.
- `pagos.tipo_evento` acepta `codi.push.payment_received`, pero Pey llama a ese aviso `codi.pn.payment_received`. Hoy `services/cobros/` traduce el nombre; podrías cambiar el `CHECK` en una migración nueva.
- Teléfono, ayudantes, fotos, solicitudes y códigos están en tablas aparte (`0004_…`) para no tocar las tuyas. Buen ejercicio: decide si `telefono` debería vivir en `alumnos` y escribe la migración que lo mueva.
- Las fechas siguen siendo texto. Con Postgres podrían ser `TIMESTAMPTZ`, con una migración que convierta las columnas.
- Tus rutas JSON de administración (`/v1/alumnos`, `/v1/talleres`, `/v1/pagos`, …) todavía no están en el documento OpenAPI. Buen ejercicio: agrega `#[derive(utoipa::ToSchema)]` a sus estructuras y `#[utoipa::path(...)]` a cada `_accion.rs`, como en las rutas de la app, y súmalas al `ApiDoc` de su recurso.
