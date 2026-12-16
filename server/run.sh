#!/usr/bin/env bash
set -eu
cd "$(dirname "$0")"
exec cargo run --locked -- --port 8080
