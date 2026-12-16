# Binding composition

Consider an independent package implementing just Property Read and one
continuing Action over HTTPS. Its compiler can take the resolved Property and
Form and produce a checked path plus a decoder for an existing read function.
For the Action it can consume Invoke and related control facts together. Its
execution side alone understands how its native job reference addresses the
original invocation. Other affordances can use a different Binding. Two unrelated implementations
need no knowledge of each other. If they share a frame pool, that pool must
protect any promised control progress even across two different Things.
If one Binding controls another's invocation, the two must agree on a
transfer of original rights, evidence and custody. [Native execution](../spec/binding-spi.md#native-execution)

Deployment can pass those functions and the required client directly. On a
Host it can register independently supplied compilers and bind completed
entries to its actual clients at instantiation. A direct compiler returns
its entry in one call. An RTOS commissioning task can retain a lowering
job while it yields, and a fixed board can pair a typed entry with its
operands at build time. A native callback or receipt can drive execution. A second client with another trust configuration is a possible
facility assignment. It introduces extra compilation only when the generated
code actually depends on the difference. A webhook Binding can need both a
registration client and a callback receiver. In the other role, the publishing
webhook Binding can keep its own bounded waits. Its Host driver can offer a
late value to Servient for checked entry into the original Producer behavior,
even after local publication. After one exposure withdraws, the client can
retire its work while serving another exposure. A one-way broker publish needs
only its native submission, outcome and release.
[Directional handoffs](../spec/binding-spi.md#data-and-control-at-an-interaction-boundary)

Making Binding code available to Preparation, admitting a Thing by name, and
acquiring a native route are three different operations historically called
registration. A statically linked deployment can dispense with the first
registry. The Servient still owns the named admission, and the facility still
owns any route it actually acquires.

These are illustrative compositions. The SPI contract is the information and
ownership that cross the Compiler and Execution boundaries. A mapping is the
relationship between a WoT interaction and its native realization. A Binding
can implement it inline, call a library or use a private interpreter.
[Binding SPI](../spec/binding-spi.md) · [Selection and target compatibility](../spec/planning.md)
