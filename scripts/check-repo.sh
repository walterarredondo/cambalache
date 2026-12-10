#!/usr/bin/env bash
set -euo pipefail

errors=0

fail() {
  echo "ERROR: $1" >&2
  errors=$((errors + 1))
}

# 1. Todo AGENTS.md debe tener un symlink hermano CLAUDE.md -> AGENTS.md
while IFS= read -r agents_file; do
  dir="$(dirname "$agents_file")"
  claude_file="$dir/CLAUDE.md"
  if [ ! -L "$claude_file" ]; then
    fail "Falta symlink relativo $claude_file -> AGENTS.md"
  else
    target="$(readlink "$claude_file")"
    if [ "$target" != "AGENTS.md" ]; then
      fail "$claude_file apunta a '$target' (se esperaba 'AGENTS.md')"
    fi
  fi
done < <(find . -name 'AGENTS.md' -not -path './.git/*' -not -path '*/target/*' -not -path '*/node_modules/*' -not -path '*/dist/*' -not -path '*/out/*' | sort)

# 2. Todo CLAUDE.md debe ser un symlink relativo a AGENTS.md
while IFS= read -r claude_file; do
  if [ ! -L "$claude_file" ]; then
    fail "$claude_file debe ser un enlace simbólico a AGENTS.md"
  else
    target="$(readlink "$claude_file")"
    if [ "$target" != "AGENTS.md" ]; then
      fail "$claude_file apunta a '$target' (se esperaba 'AGENTS.md')"
    fi
    dir="$(dirname "$claude_file")"
    if [ ! -f "$dir/AGENTS.md" ]; then
      fail "$claude_file apunta a un AGENTS.md inexistente en $dir"
    fi
  fi
done < <(find . -name 'CLAUDE.md' -not -path './.git/*' -not -path '*/target/*' -not -path '*/node_modules/*' -not -path '*/dist/*' -not -path '*/out/*' | sort)

# 3. Todo .agents/skills debe tener su symlink hermano .claude/skills -> ../.agents/skills
while IFS= read -r skills_dir; do
  base="$(dirname "$(dirname "$skills_dir")")"
  claude_skills="$base/.claude/skills"
  if [ ! -L "$claude_skills" ]; then
    fail "Falta symlink relativo $claude_skills -> ../.agents/skills"
  else
    target="$(readlink "$claude_skills")"
    if [ "$target" != "../.agents/skills" ]; then
      fail "$claude_skills apunta a '$target' (se esperaba '../.agents/skills')"
    fi
  fi
done < <(find . -type d -path '*/.agents/skills' -not -path './.git/*' -not -path '*/target/*' -not -path '*/node_modules/*' -not -path '*/dist/*' -not -path '*/out/*' | sort)

# 4. Todo SKILL.md debe incluir secciones ## Ley y ## Invariantes
while IFS= read -r skill_file; do
  if ! grep -q '^## Ley$' "$skill_file"; then
    fail "$skill_file no contiene la sección '## Ley'"
  fi
  if ! grep -q '^## Invariantes$' "$skill_file"; then
    fail "$skill_file no contiene la sección '## Invariantes'"
  fi
done < <(find . -type f -path '*/.agents/skills/*/SKILL.md' -not -path './.git/*' -not -path '*/target/*' -not -path '*/node_modules/*' | sort)

# 5. law/ y atlas/ deben mantener el mismo conjunto de módulos
law_mods="$(find law -mindepth 1 -maxdepth 1 -type d ! -name '.*' -printf '%f\n' | sort)"
atlas_mods="$(find atlas -mindepth 1 -maxdepth 1 -type d ! -name '.*' -printf '%f\n' | sort)"
if [ "$law_mods" != "$atlas_mods" ]; then
  fail "Los módulos en law/ y atlas/ no coinciden.\n  law/:   $(echo "$law_mods" | tr '\n' ' ')\n  atlas/: $(echo "$atlas_mods" | tr '\n' ' ')"
fi

# 6. No debe haber enlaces simbólicos rotos
while IFS= read -r link_path; do
  if [ ! -e "$link_path" ]; then
    fail "Enlace simbólico roto: $link_path"
  fi
done < <(find . -type l -not -path './.git/*' -not -path '*/target/*' -not -path '*/node_modules/*' -not -path '*/dist/*' -not -path '*/out/*' | sort)

# 7. Documentación en Markdown únicamente (sin .org en law/, atlas/, lab/)
while IFS= read -r org_file; do
  fail "Archivo .org no permitido (usar .md): $org_file"
done < <(find law atlas lab -type f -name '*.org' 2>/dev/null | sort)

# 8. Sin colisiones de nombres insensibles a mayúsculas/minúsculas (compatibilidad macOS)
while IFS= read -r dup_path; do
  fail "Colisión de nombre por mayúsculas/minúsculas (incompatible con macOS): $dup_path"
done < <(find . -not -path './.git/*' -not -path '*/target/*' -not -path '*/node_modules/*' -not -path '*/dist/*' -not -path '*/out/*' -not -path '*/cache/*' -not -path './docs/*' | tr '[:upper:]' '[:lower:]' | sort | uniq -d)

if [ "$errors" -gt 0 ]; then
  echo "Verificación fallida con $errors error(es)." >&2
  exit 1
fi

echo "OK: todos los invariantes del repositorio Cambalache se cumplen."
