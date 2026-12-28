# VeeHost

VeeHost is a hosting control plane for managing web applications, infrastructure and customer hosting on dedicated servers. The control plane is built with [Laravel Rust](https://laravel.com/rust) (Axum/Tokio, PostgreSQL) and a React + TypeScript + Inertia + Tailwind frontend.

This is the baseline skeleton of the project, generated from the Laravel Rust application skeleton (`laravel-rust` 0.7).

## Requirements

- Rust 1.99 or later
- Node.js 22.18+, 24.11+ or 26+
- PostgreSQL for the primary database
- Laravel CLI (`https://laravel.com/rust/docs/installation`)

## Local development

```shell
cp .env.example .env
laravel migrate
laravel dev
```

The application is served at `http://127.0.0.1:8000`.

## Useful commands

| Task | Command |
| --- | --- |
| Run the application, queue worker and Vite | `laravel dev` |
| Run console commands | `laravel list` |
| Run tests | `cargo test` |
| Lint Rust | `cargo clippy --all-targets` |
| Format Rust | `cargo fmt` |
| Typecheck frontend | `npm run types:check` |
| Lint and format frontend | `npm run check` |
| Build frontend assets | `npm run build` |

## License

VeeHost is released under the MIT license. See [LICENSE.md](LICENSE.md).
