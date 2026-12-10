#!/usr/bin/env bash
# Asistente de despliegue de Cambalache. Requiere Docker con el plugin Compose v2.
#
#   ./deploy/cambalache.sh demo                     demo en esta máquina (http://localhost:8080)
#   ./deploy/cambalache.sh demo --host 203.0.113.7  demo en un servidor, por IP
#   ./deploy/cambalache.sh demo --domain tratos.ejemplo.com   demo con HTTPS automático
#   ./deploy/cambalache.sh up | down | status | logs [servicio] | reset
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$HERE"
compose() { docker compose -f docker-compose.yml "$@"; }

say() { printf '\033[1;36m▸\033[0m %s\n' "$*"; }
die() { printf '\033[1;31m✗\033[0m %s\n' "$*" >&2; exit 1; }

need_docker() {
  command -v docker >/dev/null || die "Necesitas Docker: https://docs.docker.com/engine/install/"
  docker compose version >/dev/null 2>&1 || die "Necesitas el plugin 'docker compose' (v2)."
  docker info >/dev/null 2>&1 || die "No puedo hablar con Docker. ¿Está encendido y tienes permisos?"
}

env_get() { grep -E "^$1=" .env 2>/dev/null | tail -1 | cut -d= -f2- || true; }

public_url() {
  local d; d="$(env_get CAMBALACHE_DOMAIN)"
  if [[ -n "$d" && "$(env_get COMPOSE_PROFILES)" == *tls* ]]; then echo "https://$d"; else env_get APP_ORIGIN; fi
}

wait_healthy() {
  local port; port="$(env_get SERVER_PUBLISH)"; port="${port##*:}"; port="${port:-8080}"
  say "Esperando a que Cambalache responda…"
  for _ in $(seq 1 120); do
    if curl -fsS "http://127.0.0.1:${port}/api/v1/health" >/dev/null 2>&1 \
      || wget -qO- "http://127.0.0.1:${port}/api/v1/health" >/dev/null 2>&1; then
      return 0
    fi
    sleep 2
  done
  die "Cambalache no respondió. Revisa: ./deploy/cambalache.sh logs"
}

write_demo_env() {
  local host="localhost" domain=""
  while [[ $# -gt 0 ]]; do
    case "$1" in
      --host) host="${2:?falta el valor de --host}"; shift 2 ;;
      --domain) domain="${2:?falta el valor de --domain}"; shift 2 ;;
      *) die "Opción desconocida: $1" ;;
    esac
  done
  [[ -f .env ]] && cp .env ".env.bak.$(date +%s)" && say "Guardé tu configuración anterior como .env.bak.*"
  cp .env.example .env
  set_env() { sed -i.tmp "s|^$1=.*|$1=$2|" .env && rm -f .env.tmp; }
  if [[ -n "$domain" ]]; then
    set_env COMPOSE_PROFILES "local,tls"
    set_env CAMBALACHE_DOMAIN "$domain"
    set_env APP_ORIGIN "https://$domain"
    set_env SIWE_DOMAIN "$domain"
    set_env EVM_RPC_PUBLIC_URL "https://$domain/rpc"
    set_env SERVER_PUBLISH "127.0.0.1:8080"
    set_env ANVIL_PUBLISH "127.0.0.1:8545"
  else
    set_env APP_ORIGIN "http://$host:8080"
    set_env SIWE_DOMAIN "$host:8080"
    set_env EVM_RPC_PUBLIC_URL "http://$host:8545"
  fi
}

cmd="${1:-help}"; shift || true
case "$cmd" in
  demo)
    need_docker
    write_demo_env "$@"
    say "Compilando e iniciando (la primera vez tarda unos minutos)…"
    compose up -d --build
    wait_healthy
    say "¡Listo! Abre $(public_url) y entra como Ana, Beto o Carlos."
    say "Es una red de prueba: el dinero es ficticio."
    ;;
  up)
    need_docker
    [[ -f .env ]] || die "Falta deploy/.env. Ejecuta 'demo' o copia .env.example a .env."
    compose up -d --build
    wait_healthy
    say "Cambalache está en $(public_url)"
    ;;
  down)
    need_docker
    docker ps -aq --filter name=cambalache-ahb- | xargs -r docker rm -f >/dev/null
    compose down
    ;;
  status)
    need_docker
    compose ps
    ;;
  logs)
    need_docker
    compose logs -f --tail=100 "$@"
    ;;
  reset)
    need_docker
    read -r -p "Esto borra TODOS los tratos y la red de prueba. ¿Continuar? [s/N] " ok
    [[ "$ok" == "s" || "$ok" == "S" ]] || exit 0
    docker ps -aq --filter name=cambalache-ahb- | xargs -r docker rm -f >/dev/null
    compose down -v
    ;;
  *)
    sed -n '2,8p' "$0" | sed 's/^# \{0,1\}//'
    ;;
esac
