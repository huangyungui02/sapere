dev:
    #!/usr/bin/env bash
    set -euo pipefail

    address=127.0.0.1:8000
    health_url="http://$address/health"
    if curl --silent --max-time 1 --output /dev/null "$health_url"; then
        printf '已有服务在 %s 运行。请先停止它，或直接运行 pnpm tauri dev。\n' "$address" >&2
        exit 1
    fi

    mkdir -p .sapere-dev
    surreal db start --bind "$address" --user root --pass root surrealkv:.sapere-dev/surrealdb &
    database_pid=$!

    cleanup() {
        kill -TERM "$database_pid" 2>/dev/null || true
        wait "$database_pid" 2>/dev/null || true
    }
    trap cleanup EXIT
    trap 'exit 130' INT
    trap 'exit 143' TERM

    deadline=$((SECONDS + 30))
    until curl --fail --silent --max-time 1 --output /dev/null "$health_url"; do
        if ! kill -0 "$database_pid" 2>/dev/null; then
            printf 'SurrealDB 启动失败。\n' >&2
            exit 1
        fi
        if (( SECONDS >= deadline )); then
            printf '等待 SurrealDB 就绪超时。\n' >&2
            exit 1
        fi
        sleep 0.25
    done

    pnpm tauri dev

build *args:
    pnpm tauri build {{args}}
