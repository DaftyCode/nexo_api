# Microsoft Store listing · Ficha de Microsoft Store

Texts to paste into Partner Center → Store listings (one listing per language), plus the submission notes. Screenshots: `store/screenshots/` (1920×1080, PNG).

---

## English (en-us)

### Description

Nexo API is a fast, open source workspace for building, organizing and testing APIs, built to run entirely on your computer.

Send HTTP and GraphQL requests, organize them in collections and folders, switch between environments and keep your secrets encrypted on your device. Write pre-request and test scripts, run whole collections with data files and check every assertion. Connect to WebSocket, Socket.IO, MQTT, Kafka and gRPC services, browse and edit MongoDB databases, work with PostgreSQL, SQL Server, MySQL, MariaDB, SQLite, Cassandra, Redis, Elasticsearch and more in a SQL editor, ask an AI assistant about your requests and queries, spin up local mock servers and query JSON or CSV datasets with SQL.

Nexo API has no accounts, no cloud of its own and no telemetry: your collections, environments and history stay on your computer. Requests go only where you send them, and a collection leaves it only when you share it with your team, through your own synced folder, WebDAV server, Google Drive or OneDrive.

It is built with Rust and Tauri, so it starts quickly and uses little memory, and it is free and open source under the MIT license.

### Product features (one per line)

- HTTP, HTTPS and GraphQL requests with params, headers, bodies and authentication
- Collections and folders with inherited variables, authentication and scripts
- Environments, global and collection variables with a live preview of every value
- Encrypted vault for secrets, referenced as {{vault:name}} and redacted from results
- Pre-request and test scripts in a sandbox, with assertions and logs
- Collection runner with iterations and JSON/CSV data
- WebSocket, Socket.IO, MQTT, Kafka and gRPC clients
- Reach servers through HTTP and SOCKS5 proxies or SSH tunnels with reusable profiles
- MongoDB: explorer, aggregations, schema, indexes, shell, SQL, import/export and compare, signing in with SCRAM, X.509 or OIDC
- PostgreSQL, SQL Server, MySQL, MariaDB, SQLite, Cassandra, Redis, Elasticsearch, Drill, Hive, Ignite and files with DuckDB: navigator, SQL editor, data grid, structure editor, data transfer, compare and sync, ER diagrams, session and lock managers and server dashboards
- AI assistant run inside Nexo on your GPU, or with your own key for Anthropic, OpenAI, Google or compatible servers
- Collections shared with your team through a synced folder, a WebDAV server, Google Drive or OneDrive, encrypted with a team key
- Local mock servers and SQL queries over JSON/CSV datasets
- Import cURL, OpenAPI/Swagger, HAR, portable collections, Insomnia, Bruno, Hoppscotch and Thunder Client; export a whole workspace as a ZIP; generate code in 8 languages
- Works offline, without an account; English and Spanish; four visual themes

### What's new in this version

Nexo API 1.0.6 brings your Postman collections from a Google Drive or OneDrive folder and shares them with your team as Nexo collections.

- A Google Drive or OneDrive folder brings its Postman collections too: each is shared as a Nexo collection next to it, masked and sealed with the team key. The Postman file is left as it was.
- When Nexo makes a new team key for them, it shows it once so you can give it to your team. Your teammates then bring in the Nexo collections, never the Postman files again.
- In Google Drive, the collections you pick inside a folder come in by their names, and each one that cannot come in says why, such as the team key it needs.

### Search terms

- API client
- REST client
- HTTP requests
- GraphQL
- API testing
- gRPC
- WebSocket

### Screenshot captions

1. `en-1-request.png` — Send requests with environment variables and inspect formatted responses.
2. `en-2-light-theme.png` — A light layout with the request and the response side by side.
3. `en-3-runner.png` — Run a whole collection and check every assertion.
4. `en-4-environments.png` — Environments and variables, with secrets kept in an encrypted vault.

### Copyright and trademark info

© 2026 DaftyCode. Released under the MIT license.

---

## Español (es-es)

### Descripción

Nexo API es un espacio de trabajo rápido y de código abierto para crear, organizar y probar APIs, pensado para funcionar por completo en tu equipo.

Envía peticiones HTTP y GraphQL, organízalas en colecciones y carpetas, cambia de entorno con un clic y guarda tus secretos cifrados en tu dispositivo. Escribe scripts previos y de pruebas, ejecuta colecciones completas con archivos de datos y comprueba cada aserción. Conéctate a servicios WebSocket, Socket.IO, MQTT, Kafka y gRPC, explora y edita bases de datos MongoDB, trabaja con PostgreSQL, SQL Server, MySQL, MariaDB, SQLite, Cassandra, Redis, Elasticsearch y más en un editor SQL, pregunta a un asistente de IA por tus peticiones y consultas, arranca servidores mock locales y consulta datasets JSON o CSV con SQL.

Nexo API no tiene cuentas, ni nube propia, ni telemetría: tus colecciones, entornos e historial se quedan en tu equipo. Las peticiones solo van adonde tú las envías, y una colección solo sale cuando la compartes con tu equipo, por tu propia carpeta sincronizada, tu servidor WebDAV, tu Google Drive o tu OneDrive.

Está hecho con Rust y Tauri, así que arranca rápido y consume poca memoria, y es gratuito y de código abierto con licencia MIT.

### Características del producto (una por línea)

- Peticiones HTTP, HTTPS y GraphQL con parámetros, cabeceras, cuerpos y autenticación
- Colecciones y carpetas que heredan variables, autenticación y scripts
- Entornos, variables globales y de colección con vista previa de cada valor
- Vault cifrado para secretos, usados como {{vault:nombre}} y ocultos en los resultados
- Scripts previos y de pruebas en un entorno aislado, con aserciones y registros
- Runner de colecciones con iteraciones y datos JSON/CSV
- Clientes de WebSocket, Socket.IO, MQTT, Kafka y gRPC
- Llega a los servidores por proxies HTTP y SOCKS5 o túneles SSH con perfiles reutilizables
- MongoDB: explorador, agregaciones, esquema, índices, shell, SQL, importar/exportar y comparar, con inicio de sesión SCRAM, X.509 u OIDC
- PostgreSQL, SQL Server, MySQL, MariaDB, SQLite, Cassandra, Redis, Elasticsearch, Drill, Hive, Ignite y ficheros con DuckDB: navegador, editor SQL, rejilla de datos, editor de estructura, transferencia de datos, comparar y sincronizar, diagramas ER, gestores de sesiones y bloqueos y paneles del servidor
- Asistente de IA que funciona dentro de Nexo en tu GPU, o con tu propia clave de Anthropic, OpenAI, Google o servidores compatibles
- Colecciones compartidas con tu equipo por una carpeta sincronizada, un servidor WebDAV, Google Drive u OneDrive, cifradas con una clave de equipo
- Servidores mock locales y consultas SQL sobre datasets JSON/CSV
- Importa cURL, OpenAPI/Swagger, HAR, colecciones portables, Insomnia, Bruno, Hoppscotch y Thunder Client; exporta un workspace entero en un ZIP; genera código en 8 lenguajes
- Funciona sin conexión y sin cuenta; en español e inglés; cuatro temas visuales

### Novedades de esta versión

Nexo API 1.0.6 trae tus colecciones de Postman desde una carpeta de Google Drive u OneDrive y las comparte con tu equipo como colecciones de Nexo.

- Una carpeta de Google Drive u OneDrive trae también sus colecciones de Postman: cada una se comparte como colección de Nexo a su lado, sellada con la clave de equipo. El archivo de Postman no cambia.
- Cuando Nexo crea una clave de equipo nueva para ellas, te la enseña una vez para dársela a tu equipo. Tus compañeros traen después las colecciones de Nexo, nunca otra vez los archivos de Postman.
- En Google Drive, las colecciones que eliges dentro de una carpeta llegan con su nombre, y cada una que no puede llegar dice por qué, como la clave de equipo que necesita.

### Términos de búsqueda

- cliente API
- cliente REST
- peticiones HTTP
- GraphQL
- pruebas de API
- gRPC
- WebSocket

### Pies de las capturas

1. `es-1-request.png` — Envía peticiones con variables de entorno y revisa respuestas formateadas.
2. `es-2-light-theme.png` — Una vista clara con la petición y la respuesta lado a lado.
3. `es-3-runner.png` — Ejecuta una colección completa y comprueba cada aserción.
4. `es-4-environments.png` — Entornos y variables, con los secretos en un vault cifrado.

### Copyright y marcas

© 2026 DaftyCode. Publicado con licencia MIT.

---

## Submission options → Restricted capabilities (runFullTrust)

> Nexo API is a Win32 desktop application built with Tauri and packaged as MSIX. It requires runFullTrust to start its own local HTTP service on the loopback interface (127.0.0.1) and to host its interface in WebView2. The service only accepts connections from this computer and requires a per-session token. Optional database modules (one per engine: PostgreSQL, SQL Server, MySQL and MariaDB, SQLite, MongoDB, Cassandra, Redis, Elasticsearch, Drill, Hive, Ignite and DuckDB files) are downloaded only when the user adds a connection of that type, from the app's own GitHub release, checked against the SHA-256 listed inside the app, and run as child processes of the app. The optional local AI model (the llama.cpp server from its GitHub release and a Qwen3.5 GGUF file from Hugging Face) is downloaded only when the user asks for it, checked against the SHA-256 listed inside the app, and runs as a child process that listens only on 127.0.0.1. The app does not install system drivers or services, and does not modify system settings.

## Notes for certification (Información adicional sobre pruebas)

> No account or sign-in is required. To test: open the app, click "New", enter https://httpbin.org/get as the URL and click "Send"; the response appears below. Collections, environments and history are stored locally in the app data folder. The app needs internet access only for the requests the user sends.

## Age rating questionnaire (IARC) — guidance

The app is a developer tool. Answer "No" to violence, sexual content, gambling, drugs and purchases. It does not let users communicate with each other or share content, and it does not collect location or personal data. Expected rating: everyone / PEGI 3.
