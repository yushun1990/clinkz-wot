# ClinkZ-WoT 源码审查路径

从一个可以被代码推翻的判断开始。每节沿着真实调用关系找到状态发生变化的那一行，再找一条可能绕过它的路径。本文是阅读练习，不改变架构契约，也不代表审查已经通过。

源码链接固定在 [efd1a36b](https://github.com/yushun1990/clinkz-wot/tree/efd1a36ba82795184fd188ae65688c3c305f30f4)。在其他版本上用符号定位，记录实际审查的提交和 feature。先读函数，再用 [设计入口](docs/design.md) 和 [契约索引](docs/spec/authority.toml) 核对承诺。

## 01　现在开始 · 一份 TD 何时成为可查的 Thing？

假设同一作用域内有一个空闲的别名 `pump`。应用先调用 `inspect`，随后调用 `consume_as("pump", …)`。**先猜两次调用分别在哪一步可能改变查询结果。** 本轮只看默认 feature 下的 Host Read。

1. **确定入口。** 打开 [lib.rs](https://github.com/yushun1990/clinkz-wot/blob/efd1a36ba82795184fd188ae65688c3c305f30f4/clinkz-wot/src/lib.rs#L1-L29) 和 [Cargo features](clinkz-wot/Cargo.toml)。圈出受 `std` 控制的导出。再看 [Servient 的三个字段](https://github.com/yushun1990/clinkz-wot/blob/efd1a36ba82795184fd188ae65688c3c305f30f4/clinkz-wot/src/host.rs#L21-L58)，为每个字段写出构造者、读者和修改者。为什么 `add_binding` 需要 `&mut self`，而安装可以用 `&self`？找到内部可变性的具体位置。
2. **追返回值。** 并排看 [inspect、consume、consume_as 与 install](https://github.com/yushun1990/clinkz-wot/blob/efd1a36ba82795184fd188ae65688c3c305f30f4/clinkz-wot/src/host.rs#L60-L88) 和 [ReadTarget 的两个入口](https://github.com/yushun1990/clinkz-wot/blob/efd1a36ba82795184fd188ae65688c3c305f30f4/planning/src/host_read.rs#L260-L282)。跟进 `prepare_inner`，标出成功值在两条路径中分别交给了谁。解释 `map(drop)` 丢掉什么、保留什么。区分创建 Future 和轮询 Future。
3. **找到写入点。** 从 [ConsumerScope::install](https://github.com/yushun1990/clinkz-wot/blob/efd1a36ba82795184fd188ae65688c3c305f30f4/servient/finite/src/host_consumer.rs#L261-L281) 进入 [commit](https://github.com/yushun1990/clinkz-wot/blob/efd1a36ba82795184fd188ae65688c3c305f30f4/servient/finite/src/host_consumer.rs#L343-L467)。先遮住函数下半段，预测还需要哪些检查。再找出两次获取目录锁的位置，逐项标记锁内外发生的工作。区分候选对象构造、目录修改、其他查询者能够观察到修改这三个时刻。
4. **反向查证。** 从 [get 和 list](https://github.com/yushun1990/clinkz-wot/blob/efd1a36ba82795184fd188ae65688c3c305f30f4/servient/finite/src/host_consumer.rs#L250-L260) 跟到实际查找。用 Find All References 查 `commit`、`Directory::expect` 和 `Registration` 的所有构造点。确认普通安装和替换对已占用的 key 各有什么权限。最后核对 [SAFE-AUTH-001](docs/spec/runtime-safety.md#scoped-thing-addressing)。

### 在编辑器旁手推两次中断

| 暂停位置 | 改变一个条件 | 要在源码里找到的证据 |
|---|---|---|
| A 完成第一次目录检查，尚未重新加锁 | B 抢先注册同名 Thing | 先验证两个调用能否共享该 scope 并如此交错。若可达，圈出决定胜负的检查、A 的返回值和最终查询结果 |
| 候选对象有两个属性，第一个已 pin | 第二个 pin 返回错误 | 沿着 `?` 逆序列出 guard、候选对象和容量凭证的析构顺序。找出谁还持有 definition，旧注册是否受影响 |

**本节停笔条件**　关掉编辑器，写出从 `consume_as` 到目录写入的函数链。重新打开源码，给每个箭头补上实参、返回类型和出错后仍然存活的对象。最后用一行代码解释为什么一次成功的检查不能替代提交时的检查。若无法证明交错可达，保留为假设。

## 02　领域语义 · 谁决定一个操作的含义？

读 [Operation](https://github.com/yushun1990/clinkz-wot/blob/efd1a36ba82795184fd188ae65688c3c305f30f4/core/src/operation.rs#L5-L32)、[Thing 的字段](https://github.com/yushun1990/clinkz-wot/blob/efd1a36ba82795184fd188ae65688c3c305f30f4/td/src/thing.rs#L62-L132)、[FormOwner 与 ResolvedFormFacts](https://github.com/yushun1990/clinkz-wot/blob/efd1a36ba82795184fd188ae65688c3c305f30f4/td/src/semantic.rs#L167-L200)。选一个没有显式 op 的 Property Form，查找默认操作的推导函数和调用者。再把 Form 放到 Thing 根部，重新走一遍。沿 [PropertyCollectionSchema 与 select](https://github.com/yushun1990/clinkz-wot/blob/efd1a36ba82795184fd188ae65688c3c305f30f4/core/src/collection.rs#L98-L179) 检查集合操作如何选择成员。

**交付**　对同一个输入列出原始字段、推导事实、允许的操作、拒绝位置。检查是否有执行代码自行重复推导 TD 语义。对照 [TD 契约](docs/spec/td.md)。

## 03　Preparation · 一个属性可用，整个 Thing 就能安装吗？

从 [prepare_inner](https://github.com/yushun1990/clinkz-wot/blob/efd1a36ba82795184fd188ae65688c3c305f30f4/planning/src/host_read.rs#L283-L399) 顺着 [select_form 与 check_coverage](https://github.com/yushun1990/clinkz-wot/blob/efd1a36ba82795184fd188ae65688c3c305f30f4/planning/src/host_read.rs#L400-L545) 读到 [ReadDefinition](https://github.com/yushun1990/clinkz-wot/blob/efd1a36ba82795184fd188ae65688c3c305f30f4/core/src/host_read.rs#L335-L379)。手推两个例子。第一例是同一属性的两个备选 Form 只有一个可用。第二例是两个必需属性中有一个完全无法覆盖。再查 `inspect` 的行数限制是否影响准入决定。

**交付**　标明循环遍历的单位、允许继续的失败、终止整个准备的失败，以及失败时已编译产物的去向。对照 [Planning](docs/spec/planning.md)。

## 04　Plan 与 Program · 两台同型号泵究竟能共享什么？

先从 [安装方接收的实际类型](https://github.com/yushun1990/clinkz-wot/blob/efd1a36ba82795184fd188ae65688c3c305f30f4/servient/finite/src/host_consumer.rs#L343-L410) 倒推 [PreparedRead、Assignment、AssignedRead](https://github.com/yushun1990/clinkz-wot/blob/efd1a36ba82795184fd188ae65688c3c305f30f4/core/src/host_read.rs#L237-L344)，再查 [LogicalInteractionPlan](https://github.com/yushun1990/clinkz-wot/blob/efd1a36ba82795184fd188ae65688c3c305f30f4/core/src/plan.rs#L14-L98) 的所有引用和 [HttpReadProgram](https://github.com/yushun1990/clinkz-wot/blob/efd1a36ba82795184fd188ae65688c3c305f30f4/protocol-bindings/protocols/http/src/host_read.rs#L73-L114) 的构造。先证明这些类型是否出现在同一条路径上。名称相似不能证明存在调用关系。

**交付**　逐字段标出语义、目标地址、配置身份、实例身份和单次调用状态。把泵 B 的凭证或地址单独改变，指出哪一段可以复用、哪一段必须重新绑定，区分理论可共享与实际代码共享。

## 05　Binding SPI · 协议知识在哪里结束？

从 [ReadProvider 与 ReadBinding](https://github.com/yushun1990/clinkz-wot/blob/efd1a36ba82795184fd188ae65688c3c305f30f4/planning/src/host_read.rs#L43-L108) 追到 [NativePropertyRead 和 ReadWorkers](https://github.com/yushun1990/clinkz-wot/blob/efd1a36ba82795184fd188ae65688c3c305f30f4/core/src/host_read.rs#L183-L236)，再读 [HTTP 的 qualify、read 与 Lane::drop](https://github.com/yushun1990/clinkz-wot/blob/efd1a36ba82795184fd188ae65688c3c305f30f4/protocol-bindings/protocols/http/src/host_read.rs#L115-L189)。沿实际发送点反查授权、编码、连接占用和失败回收。遇到委托继续进入被调函数。

**交付**　假设更换传输协议，列出需要改动的函数。任何要求修改 Core 的地方都说明具体依赖和替代设计。用 [Binding SPI](docs/spec/binding-spi.md) 检查责任归属。

## 06　Consumer · 旧句柄、在途请求和返回值

从 [替换与移除](https://github.com/yushun1990/clinkz-wot/blob/efd1a36ba82795184fd188ae65688c3c305f30f4/servient/finite/src/host_consumer.rs#L285-L334) 追到 [accept_read 和 run_read](https://github.com/yushun1990/clinkz-wot/blob/efd1a36ba82795184fd188ae65688c3c305f30f4/servient/finite/src/host_consumer.rs#L611-L779)，并排读 [ReadGate、authorize_send、mark_effect](https://github.com/yushun1990/clinkz-wot/blob/efd1a36ba82795184fd188ae65688c3c305f30f4/core/src/host_read.rs#L387-L550)。把撤销分别放在接收前、发送前、发送后但结果交付前。对每个位置检查是否存在真实暂停点和独立撤销入口。

**交付**　每种时序分别写出能否发送、能否交付、效果是否已知、谁仍持有结果。再看 [ConsumerDrain](https://github.com/yushun1990/clinkz-wot/blob/efd1a36ba82795184fd188ae65688c3c305f30f4/servient/finite/src/host_consumer.rs#L478-L497)，找出它究竟等待哪一个对象。对照 [运行时契约](docs/spec/runtime-safety.md)。

## 07　Producer · 发布、行为入口和退休

从 [prepare](https://github.com/yushun1990/clinkz-wot/blob/efd1a36ba82795184fd188ae65688c3c305f30f4/servient/src/producer.rs#L187-L287) 到 [revoke、retire 与 step](https://github.com/yushun1990/clinkz-wot/blob/efd1a36ba82795184fd188ae65688c3c305f30f4/servient/src/producer.rs#L288-L387)，跟进 [逻辑撤销](https://github.com/yushun1990/clinkz-wot/blob/efd1a36ba82795184fd188ae65688c3c305f30f4/servient/finite/src/host.rs#L563-L581) 和 [调度至 handler.handle](https://github.com/yushun1990/clinkz-wot/blob/efd1a36ba82795184fd188ae65688c3c305f30f4/servient/finite/src/host.rs#L706-L857)。分别定位发布、入口开放、权限撤销和行为接受的写入点。继续往下读 Handler 返回错误时的处理，追到原始请求的最终去向。

**交付**　画两条时间线。一条在收到请求后、进入应用前撤销，另一条在应用已经产生效果后关闭。解释两条路径各自还能阻止什么。反查其他 Handler 入口，限制结论适用范围。对照 [SAFE-PUBLISH-001](docs/spec/runtime-safety.md#producer-publication)。

## 08　Action 与通知 · 谁欠谁一次结束？

分两次读。先看 [ConsumerActionExchange](https://github.com/yushun1990/clinkz-wot/blob/efd1a36ba82795184fd188ae65688c3c305f30f4/core/src/consumer_action.rs#L85-L108)、[Exchange 与 Invocation](https://github.com/yushun1990/clinkz-wot/blob/efd1a36ba82795184fd188ae65688c3c305f30f4/servient/finite/src/consumer_action.rs#L600-L659) 和 [invoke_action 与关闭](https://github.com/yushun1990/clinkz-wot/blob/efd1a36ba82795184fd188ae65688c3c305f30f4/servient/finite/src/consumer_action.rs#L898-L1021)，追踪调用者放弃等待后谁驱动清理。再从 [通知响应与取消类型](https://github.com/yushun1990/clinkz-wot/blob/efd1a36ba82795184fd188ae65688c3c305f30f4/core/src/notification.rs#L307-L365) 进入 [订阅、响应、停止与清理](https://github.com/yushun1990/clinkz-wot/blob/efd1a36ba82795184fd188ae65688c3c305f30f4/servient/finite/src/consumer_notification.rs#L388-L536)，追到具体实现。

**交付**　逐项区分停止本地等待、远端取消、回复交付和物理释放。为一次迟到响应找出原始身份凭证以及拒绝误投到新实例的检查。若源码没有连接到真实协议实现，明确写出追踪终点。对照 [Interaction Core](docs/spec/interaction-core.md)。

## 09　资源与部署 · 钱在哪一步花掉，谁归还？

用 [Quota、Slot 和 Registration](https://github.com/yushun1990/clinkz-wot/blob/efd1a36ba82795184fd188ae65688c3c305f30f4/servient/finite/src/host_consumer.rs#L49-L110) 重走第 01 节的失败路径。对照 [Producer 的 Funding](https://github.com/yushun1990/clinkz-wot/blob/efd1a36ba82795184fd188ae65688c3c305f30f4/servient/src/producer.rs#L27-L65)。随后并排阅读 [借用式 ReadRuntime](https://github.com/yushun1990/clinkz-wot/blob/efd1a36ba82795184fd188ae65688c3c305f30f4/servient/finite/src/borrowed_consumer.rs#L95-L211) 和 [Host 接受与执行](https://github.com/yushun1990/clinkz-wot/blob/efd1a36ba82795184fd188ae65688c3c305f30f4/servient/finite/src/host_consumer.rs#L630-L709)，找出共同语义和各自的存储所有者。检查 Cargo feature 与实际依赖后再判断部署能力。

**交付**　选一个具体资源，写全申请、转移、正常释放、失败释放、长期保留五种情况。区分逻辑名额、真实内存和 Binding 自有资源。对照 [Foundation](docs/spec/foundation.md) 和 [ADR-0028](docs/ADRs/0028-capability-oriented-engine-composition.org)。

## 10　反向查漏 · 哪些代码没有被以上路径触及？

在仓库根目录用以下命令枚举受版本控制的 Rust 文件和清单。将未读文件按职责分组，优先检查其他构造入口、条件编译分支、宏生成实现和析构路径。单独核查 Discovery、编解码器、其他协议模块、示例、工具与测试。测试可用于验证反例，不能代替生产调用链。

```sh
git rev-parse HEAD
git ls-files -- '*.rs' 'Cargo.toml'
git grep -n -E 'impl.*Drop for|#\[cfg|include!|macro_rules!' -- '*.rs'
```

**交付**　给每个候选冗余抽象找出全部使用者，说明删掉后哪条能力会消失、哪些复杂度会转移。通读一个函数只覆盖这条路径，不能据此标记整份文件已审。

## 自用记录

每轮只留能让自己复查的证据。发现疑点后先用类型约束、锁、生命周期和其他调用者尝试推翻它。需要运行验证时，优先构造最小反例。

```text
提交 / feature / 入口
我预期的规则与理由
实际调用链 / 状态写入点 / 最后可阻止副作用的位置
反例的前置条件 / 可达性 / 观察到的结果
成功和失败后各对象的所有者
判断（已证实缺陷、风险、设计取舍、证据不足）与更简单的方案
已读符号 / 尚未覆盖的入口
```
