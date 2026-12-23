---
name: rust-guidelines
description: Use before writing, editing or reviewing Rust code or Cargo.toml files in this project. Microsoft's Pragmatic Rust Guidelines (errors, API design, docs, lints, async, performance).
---

# Pragmatic Rust Guidelines

Le texte complet est dans [guidelines.txt](guidelines.txt). Il est long : ne le lis pas d'un bloc.

1. Liste les titres : `grep -nE '^#{1,2} ' .claude/skills/rust-guidelines/guidelines.txt`
2. Lis les sections qui touchent à ta tâche (chaque règle a un identifiant `M-...`).
3. Applique-les. Un écart volontaire est noté avec sa raison
   (`#[expect(..., reason = "...")]` pour un lint).

Copyright (c) Microsoft Corporation, licence MIT.
Source : https://microsoft.github.io/rust-guidelines/agents/all.txt
(généré depuis les sources GitHub `microsoft/rust-guidelines`, commit 28f8306).
