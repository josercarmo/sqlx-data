# Contributing to SQLx-Data

Thank you for your interest in contributing to SQLx-Data! This guide will help you set up the development environment and understand our workflow.

## Development Setup

### Prerequisites

- Rust toolchain (latest stable)
- Docker and Docker Compose
- Git

### Run the tests

Select one backend per Cargo invocation. SQLx checks queries at compile time, so prepare a local test database first.

```bash
export DATABASE_URL="sqlite:$PWD/test.db"
for migration in test-integration-sqlite/tests/migrations/*.sql; do
    sqlite3 test.db < "$migration"
done
cargo test -p test-integration-sqlite
```

For PostgreSQL or MySQL, start the matching service in `docker-compose.yml`, apply the migrations in its test package, and set `DATABASE_URL` to a test account that can create databases. Run `cargo test -p test-integration-postgresql` or `cargo test -p test-integration-mysql`.

## Project Structure

```
sqlx-data/
├── sqlx-data/                 # Core library (needs features)
├── sqlx-data-macros/          # Procedural macros (needs features)
├── sqlx-data-params/          # Parameter builders (needs features)
├── sqlx-data-parser/          # SQL parsing utilities (needs features)
├── sqlx-data-integration/     # Integration helpers (needs features)
├── test-integration-sqlite/   # SQLite integration tests (no features)
├── test-integration-mysql/    # MySQL integration tests (no features)
├── test-integration-postgresql/ # PostgreSQL integration tests (no features)
├── docker-compose.yml         # Database containers
└── .env                       # Database configuration
```

## Feature Development

### Adding New Features

1. **Start with core implementation** in `sqlx-data/` (with features)
2. **Add macro support** in `sqlx-data-macros/` (with features)
3. **Write integration tests** in appropriate `test-integration-*/` package (no features)
4. **Update documentation** in `readme.md`

### Database-Specific Features

When adding database-specific functionality:

1. **Implement in core** with feature flags
2. **Add integration tests** in the specific test package
3. **Document differences** in the README

### Testing Strategy

- **Unit tests**: Test individual functions with features
- **Integration tests**: Test complete workflows with real databases (no features)
- **Doc tests**: Ensure documentation examples work with features

## Pull Request Guidelines

1. **One feature per PR**
2. **Include tests** for new functionality
3. **Update documentation** if needed
4. **Follow existing code style**
5. **Ensure all tests pass** with proper setup

### Before Submitting

```bash
# For SQLite development
cargo check --features "sqlite,json"
cargo test --features "sqlite,json"
cargo clippy --features "sqlite,json"
cargo test --package test-integration-sqlite

# Format code
cargo fmt
```

## Getting Help

- **Issues**: Create a GitHub issue for bugs or feature requests
- **Discussions**: Use GitHub Discussions for questions
- **Documentation**: See [the README](readme.md)

## License

By contributing, you agree that your contributions will be licensed under the same license as the project (MIT).

Thank you for contributing to SQLx-Data! 🦀✨