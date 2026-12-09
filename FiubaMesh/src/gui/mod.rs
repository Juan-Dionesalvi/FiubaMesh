pub mod advanced_settings;
pub mod app;
pub mod parameters;
pub mod threads;
pub mod vistas;
mod app_configuration;
mod widgets;
mod gui_listener;

/*
- app.rs      Estado de la app (MiApp), recepción de mensajes y reacción a botones.
- vistas.rs   Qué se dibuja en cada pantalla.
- widgets.rs  Piezas sueltas (campos, botones) y los datos que editan.
- threads.rs  El trabajo pesado, en threads aparte para que la ventana no se congele.
Los threads avisan a la ventana con mensajes (enum Message): progreso, comandos
ejecutados, error o fin. app.rs los lee en cada frame y actualiza el estado.
*/
