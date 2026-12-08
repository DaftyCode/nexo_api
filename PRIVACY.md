# Privacy policy · Política de privacidad

_Last updated 8 December 2026 · Última actualización el 8 de diciembre de 2026_

## English

Nexo API is a desktop application with an optional local web version for building and testing APIs. It runs on your computer and does not have accounts. The app has no analytics, telemetry, advertising or tracking. Its local service only listens on your computer. The local web version uses a session cookie to access that service and stores preferences such as your theme in the browser.

**Data on your computer.** Collections, environments, variables, history, settings and AI conversations are stored on your computer. Secrets saved in the vault are encrypted with AES-256-GCM. By default, Nexo keeps the encryption key in your operating system's credential store when available and uses a local key file otherwise. Nexo limits the size or number of stored history entries, collection runs, revisions, cookies and logs.

**Connections and integrations.** When you send an API request or use a real-time connection, database, OAuth provider, Git remote, MCP server or proxy, the configured service receives the data and any credentials needed for that operation. Some OAuth 2.0 browser sign-ins use a page hosted on GitHub Pages to return the authorization response to Nexo on your computer. Query parameters in the redirect URL reach GitHub Pages as part of the page request. External services handle the data they receive under their own privacy policies.

**Shared collections.** When you share a collection, Nexo writes the collection and any environments you choose to a `.nexo-collection` file at the location you select. A sync provider or WebDAV server may receive that file. Nexo strips secret environment values from the shared copy. Encryption is enabled by default and uses AES-256-GCM with a team key stored in each participant's vault. You can turn off encryption when creating the shared file.

**AI assistant.** The assistant is off by default. With a local model, chat processing runs on your computer. If you choose an external provider, Nexo sends the conversation and the context the assistant uses directly to that provider. Depending on your settings and what the assistant reads, that context can include API requests, response headers or bodies, and database metadata or query results. Nexo redacts vault values from the conversation and tool results, applies the masking rules you configure for agents, and uses the provider API key to authenticate the connection. The provider's policy governs its use and retention of the data it receives.

**Downloads.** When a database module needs to be installed, Nexo can download it from GitHub Releases. If you install the local AI model offered in the app, Nexo downloads the runtime from GitHub Releases and the model from Hugging Face. These services receive the usual connection information, such as your IP address and the file requested. Nexo checks each download against the expected SHA-256 checksum.

**Deleting data.** You can remove items through the app where deletion is available, or close Nexo and remove its local data folder. If you use the local web version, you can also clear Nexo's site data in your browser. Manage exported files, shared copies and data already sent to external services separately.

**Microsoft Store.** If you install Nexo API from the Microsoft Store, Microsoft may collect information about your use of the Store, including installation and updates. [Microsoft Privacy Statement](https://www.microsoft.com/en-us/privacy/privacystatement/)

**Contact.** For privacy questions or requests, use the public issue tracker. [Nexo API issues](https://github.com/DaftyCode/nexo_api/issues)

## Español

Nexo API es una aplicación de escritorio con una versión web local opcional para crear y probar APIs. Funciona en tu equipo y no tiene cuentas. La aplicación no tiene analítica, telemetría, publicidad ni seguimiento. Su servicio local solo escucha en tu equipo. La versión web local usa una cookie de sesión para acceder a ese servicio y guarda preferencias como el tema en el navegador.

**Datos en tu equipo.** Las colecciones, los entornos, las variables, el historial, los ajustes y las conversaciones con el asistente de IA se guardan en tu equipo. Los secretos del vault se cifran con AES-256-GCM. Por defecto, Nexo guarda la clave de cifrado en el almacén de credenciales del sistema operativo si está disponible y usa un archivo local en caso contrario. Nexo limita el tamaño o el número de entradas del historial, ejecuciones de colecciones, revisiones, cookies y registros que guarda.

**Conexiones e integraciones.** Cuando envías una petición de API o usas una conexión en tiempo real, una base de datos, un proveedor OAuth, un remoto Git, un servidor MCP o un proxy, el servicio configurado recibe los datos y las credenciales necesarias para esa operación. Algunos inicios de sesión OAuth 2.0 en el navegador usan una página alojada en GitHub Pages para devolver la respuesta de autorización a Nexo en tu equipo. Los parámetros de consulta de la URL de redirección llegan a GitHub Pages al solicitar la página. Los servicios externos tratan los datos que reciben según sus propias políticas de privacidad.

**Colecciones compartidas.** Cuando compartes una colección, Nexo guarda la colección y los entornos que elijas en un archivo `.nexo-collection` en la ubicación que indiques. Un proveedor de sincronización o un servidor WebDAV puede recibir ese archivo. Nexo quita los valores secretos de los entornos de la copia compartida. El cifrado está activado por defecto y usa AES-256-GCM con una clave de equipo guardada en el vault de cada participante. Puedes desactivar el cifrado al crear el archivo compartido.

**Asistente de IA.** El asistente está desactivado por defecto. Con un modelo local, el chat se procesa en tu equipo. Si eliges un proveedor externo, Nexo le envía directamente la conversación y el contexto que usa el asistente. Según tus ajustes y lo que lea el asistente, ese contexto puede incluir peticiones de API, cabeceras o cuerpos de respuesta y metadatos de bases de datos o resultados de consultas. Nexo oculta los valores guardados en el vault en la conversación y en los resultados de las herramientas, aplica las reglas de enmascarado que configures para los agentes y usa la clave de API del proveedor para autenticar la conexión. El uso y la conservación de los datos que recibe se rigen por la política del proveedor.

**Descargas.** Cuando hace falta instalar un módulo de base de datos, Nexo puede descargarlo de GitHub Releases. Si instalas el modelo de IA local que ofrece Nexo, la aplicación descarga el motor de GitHub Releases y el modelo de Hugging Face. Estos servicios reciben los datos habituales de conexión, como tu dirección IP y el archivo solicitado. Nexo verifica cada descarga con el SHA-256 esperado.

**Borrado de datos.** Puedes borrar elementos desde la app cuando exista esa opción o cerrar Nexo y eliminar su carpeta de datos local. Si usas la versión web local, también puedes borrar los datos del sitio de Nexo en el navegador. Gestiona por separado los archivos exportados, las copias compartidas y los datos que ya hayas enviado a servicios externos.

**Microsoft Store.** Si instalas Nexo API desde Microsoft Store, Microsoft puede recopilar información sobre el uso de la tienda, incluidas la instalación y las actualizaciones. [Declaración de privacidad de Microsoft](https://www.microsoft.com/es-es/privacy/privacystatement)

**Contacto.** Para dudas o solicitudes sobre privacidad, usa el registro público de incidencias. [Incidencias de Nexo API](https://github.com/DaftyCode/nexo_api/issues)
