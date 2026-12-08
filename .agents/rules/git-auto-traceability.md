---
trigger: always_on
---

# Rastreabilidade Automática Git / GitHub (THZ-TinyOS)

A cada novo recurso, novidade, correção ou entrega documental concluída e validada localmente:

1. **Branch Dedicada:** Nunca faça commit direto em `main`/`master`. Crie ou utilize uma branch dedicada (`feat/...`, `fix/...`, `docs/...`, `refactor/...`, `chore/...`) com escopo isolado.
2. **Commits Atômicos (Conventional Commits):** Agrupe alterações coesas em commits atômicos (`feat(escopo): ...`, `fix(escopo): ...`, `docs(escopo): ...`).
3. **Push e Pull Request (PR):** Envie a branch com `git push -u origin <branch>` e abra (ou atualize) o PR no GitHub usando `gh pr create` com:
   - Título no padrão Conventional Commits
   - Corpo estruturado contendo **Resumo**, **Componentes Impactados** e **Garantia de Qualidade**
4. **ADRs para Decisões Estruturais:** Mudanças arquiteturais relevantes devem acompanhar um registro em `docs/adr/`.
