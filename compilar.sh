#!/bin/sh
# Compila AntiTelemetria.exe. Hace falta: Go, Rust con el destino x86_64-pc-windows-gnu y MinGW-w64.
# En Windows, desde Git Bash:  CC=gcc WINDRES=windres ./compilar.sh
set -e
cd "$(dirname "$0")"
mkdir -p lib
(cd motor && CC=${CC:-x86_64-w64-mingw32-gcc} CGO_ENABLED=1 GOOS=windows GOARCH=amd64 go build -trimpath -ldflags "-s -w" -buildmode=c-archive -o ../lib/libmotor.a .)
(cd recursos && ${WINDRES:-x86_64-w64-mingw32-windres} app.rc app.o)
MOTOR_LIB="$(pwd -W 2>/dev/null || pwd)/lib" cargo build --release --locked --target x86_64-pc-windows-gnu
