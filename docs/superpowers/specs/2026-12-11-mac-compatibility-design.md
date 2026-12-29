# Mac document and browser compatibility continuation

The owner authorized implementation, tests, independent reviews, docs and commit/push on
`feature/macbook`. Manual installed-app acceptance and Apple publisher signing remain owner work.

## Approach

Extend existing positive adapters rather than granting generic app automation. A generic control
checkbox for unknown apps was rejected because signing cannot distinguish a document editor from
an unknown terminal. A new remote control protocol is unnecessary: the current action vocabulary,
source-editor proof and signed paired browser transport already support the required operations.

1. Remove the accidental single-profile browser restriction. Probe a bounded stable set under
   one deadline and accept exactly one nonprivate native-window match. Retained operations stay
   bound to their original exact trusted connection and document. Ambiguity or trust changes refuse.
2. Admit primary-source-identified VS Code variants through the existing writable main-editor
   ancestry proof, capture classification, family blocklist aliases and wire labels. Optional
   additional native editors require exact primary-source IDs, explicit local signature pins and
   unchanged whole-window/control proof. No suffix or inverse terminal test grants editing.
3. Extend the strict native document adapter with named row/cell/disclosure selection and ordinary
   writable text word selection. No secondary clicks, links, menus, terminal keys or execution.
   Double clicks require the actual writable text target to remain focused before delivery.

No new service, dependency, environment variable, database or browser permission. Existing
profiles/approvals and hosted clients remain compatible. Deadlines, source identity, private-state,
account generation, input cancellation and per-event final checks remain mandatory.

Tests use synthetic metadata/processes/providers and disposable local files only. Passing these
checks does not prove that a particular installed application exposes compatible AX metadata.
