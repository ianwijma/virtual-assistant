# Skills and other ways to extend the harness

Instructions an assistant can load when it needs them, and the few
places where the harness can be extended. Part of
[the harness design](README.md).

Status: proposal. None of this is in the first release.

A **skill** is a folder with a `SKILL.md` file: a name, a description
and instructions for the model, sometimes with scripts and other files.
It is an open format that Claude Code, Codex, Goose, OpenCode, Pi and
Hermes Agent all read.

## Proposal

### Skills that are instructions

- **The assistant is told the name and description of each skill,**
  about 50 to 100 tokens each, and nothing more.
- **A tool loads the full text** when the model asks for a skill. The
  format's own guide describes this for a model that cannot read files.
- **There are few of them,** about fifteen at most for one assistant,
  since each costs words in every prompt.
- **A skill belongs to an assistant,** like a module.
- **A skill can come from a tool server.** MCP has a way to offer
  skills with a fingerprint of each file; OpenCode reads them so.

### Skills with scripts

A skill with scripts needs a place to run them. The harness gives the
model no shell.

- **Not offered** until there is a closed place to run a script.
- **What others use:** Codex closes a script in with bubblewrap and
  seccomp, which also work on a small ARM box, and lets the network
  through a filter. Hermes Agent uses containers. No harness that was
  read uses WebAssembly or a small virtual machine.
- **If it is built:** closed in, no network, and each skill approved by
  an admin.

### Skills the assistant writes itself

Hermes Agent lets the model write its own skills. A skill is
instructions the model follows later, so a skill written from what a
guest said, or from an email, is a way to plant instructions.

- **Not built.** If it ever is, a skill is used only after an admin has
  read and approved it.

### Places to extend

The harnesses that were read have between ten and thirty places where
other code can step in. Four give most of the value, and all four are
inside the server, not open to outside code:

| Place | Used for |
|---|---|
| Before a tool runs | The gateway, see [tools](tools.md) |
| After a tool ran | Cutting and cleaning the result, and marking the turn |
| At the start of a turn | Choosing the tools, adding what is remembered |
| When an approval is answered | Carrying on |

### No plugin format

Modules are internal, see [modules](../modules/README.md). There is no
format for installing code from outside. If one is ever wanted, the
format of Claude Code's plugins is the one to take, since Codex reads
it too.

## Open questions

- Agree to the proposal above.
- After the first release: may a household add skills, and who may: an
  admin only, or a person for their own assistant?
- Skills with scripts: are they wanted at all, given that they need a
  closed place to run and an admin's approval for each?
