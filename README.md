# Taller de Programacion Rusteze

## Integrantes
Galante Marco, padrón 113069
Giacopello Marco, padrón 113156
Dionesalvi Juan Francisco, padrón 113203
Guerrero Nicolás, padrón 112514

## Descripción del proyecto:
FiubaMesh es un proyecto desarrollado en el marco de la materia Taller de Programación (cátedra Deymonnaz), para el Departamento de Ingeniería Naval de la Facultad de Ingeniería de la Universidad de Buenos Aires (FIUBA).

Se trata de una herramienta de generación semiautomática de mallas computacionales para simulaciones de dinámica de fluidos (CFD), específicamente orientada al análisis de hélices marinas.

Basado en el mallador de código abierto de OpenFOAM 14, el proyecto busca ofrecer una interfaz intuitiva y accesible que permita generar mallas de calidad en pocos minutos, simplificando y agilizando un proceso que tradicionalmente requiere conocimientos técnicos específicos.

### Compilacion
```bash
cargo build --release
```

### Como correr
```bash
cargo run --release
```

Es necesario lanzar la ejecución desde la carpeta `FiubaMesh` para que todas las funcionalidades anden como se desea.

## Como testear
```bash
cargo test
```
