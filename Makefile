.PHONY: dev test lint fmt db-up db-down db-backup db-restore new-module build

dev:
	cargo run

test:
	cargo test

lint:
	cargo clippy --all-targets -- -D warnings

fmt:
	cargo fmt --all

build:
	cargo build --release

db-up:
	docker compose up -d postgres

db-down:
	docker compose down

db-backup:
	@mkdir -p backups
	pg_dump -h 127.0.0.1 -U zaq rusjak_dev > backups/rusjak_$$(date +%Y%m%d_%H%M%S).sql

db-restore:
	psql -h 127.0.0.1 -U zaq -d rusjak_dev < $(FILE)

new-module:
	./scripts/new_module.sh $(NAME)
