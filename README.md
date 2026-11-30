# Deadwatch

使用 Bevy 0.19 构建的 2.5D 生存割草游戏。已实现有限波次、Boss、胜利结算、四武器及进化、状态效果、角色档案、局外成长、设置、内容编辑与录像诊断。玩法在二维平面上运行，表现层用正交 Camera3d、带动画模型和实体障碍呈现斜俯视场景。当前是开发版，运行验收状态见 [路线图](docs/ROADMAP.md)。

## 运行

在工作区根目录执行：

```bash
cargo run
# 或显式选择游戏
cargo run -p deadwatch
```

也可从 `apps/deadwatch` 运行 `cargo run`。开发资源从游戏包的 assets 目录加载；打包时可将该目录放到可执行文件旁。启动优先读取磁盘上的 RON 配置，不需要重新编译；配置缺失或无效时使用编译期内嵌的同一份 `assets/config/` 快照作为回退。`assets/config/` 是唯一配置来源，日常调参只修改它。

正常启动进入主菜单，提供 Start Game、Save Slots、Settings、Camp 和 Exit。菜单期间不创建对局、不刷怪、不扣血，也不写入开局记录；录像和压测命令仍直接进入对局。菜单可用鼠标，或方向键 / Tab 选择、Enter 确认、Esc 返回。

三个存档槽分别使用 `profile.json`、`profile-2.json`、`profile-3.json`，第一个直接兼容原有档案，无需迁移文件。选择空槽本身不写盘，开始游戏或修改设置时才创建档案。只能在主菜单切换存档；损坏且无法恢复或版本不兼容的槽位显示不可用，不会用空档覆盖。暂停面板可返回主菜单，放弃对局需确认且不发放本局奖励；已保存的场外升级、任务和设置保留。存档不包含战斗中途续玩。

验收或便携运行可设置 `DEADWATCH_PROFILE_DIR` 指向独立存档目录，仍兼容旧变量 `BEVY_ROUGE_PROFILE_DIR`，两者都有值时优先使用新变量。未设置时沿用原 `org / survivors / bevy-rouge` 用户数据目录；改名不改变存档位置和格式标识，也不会重置成长。

开发时启用配置文件监听：

```bash
cargo run --features hot-reload
```

默认构建不包含文件监听。这里的热更新仅指配置数据，不包含动态库、Rust 代码热替换或运行时能力管理器。

- `WASD` 或方向键移动
- `Esc` 暂停或继续
- `F3` 切换性能面板
- 暂停或结算时 `F2` 打开营地档案
- 升级时点击卡片或按 `1`、`2`、`3`
- 游戏结束时按 `R` 或点击按钮重开
- 手柄左摇杆 / 十字键移动，Start 暂停；升级时十字键左右选择、South 确认
- 暂停或结算面板的 Camp / Profile 可领取任务奖励、购买永久升级、选择角色、手动保存和调整设置；永久升级从下一局生效
- Content 打开数值编辑器；Apply 排队到下一局，Export 输出到用户数据目录的新目录

## 工作区结构

```text
.
├── Cargo.toml                        # 虚拟 Workspace、公共依赖与构建配置
├── Cargo.lock
├── apps/
│   └── deadwatch/                    # 具体游戏
│       ├── Cargo.toml
│       ├── assets/config/
│       │   ├── gameplay.ron          # 玩家、敌人、波次和掉落
│       │   ├── weapons.ron           # 武器 ID、行为、等级、初始装备和预算
│       │   └── framework.ron         # 角色、局外成长、奖励、被动构筑与属性边界
│       └── src/
│           ├── main.rs               # 应用与资源路径
│           ├── game/
│           │   ├── arsenal.rs        # 武器定义、校验和局内装备
│           │   ├── configuration.rs  # 配置加载、热更新与下一局快照
│           │   ├── config_live.rs    # 可在局内更新的字段
│           │   ├── config_validation.rs
│           │   ├── drops.rs          # 游戏掉落规则，组合基础库权重表
│           │   ├── waves.rs          # 精英规则，组合基础库波次时序
│           │   ├── defaults/         # gen_framework.py 内容生成脚本（RON 已单源化至 assets/config）
│           │   ├── build.rs          # 被动构筑与升级候选
│           │   ├── resources.rs      # 局内统计，组合基础库经验进度
│           │   └── systems/
│           │       ├── weapons.rs    # 自动索敌、扇形和放射弹丸
│           │       ├── orbitals.rs   # 环绕武器数量与移动
│           │       ├── combat.rs     # 命中、伤害与接触
│           │       ├── loot.rs       # 经验与回血掉落
│           │       └── ...           # 生命周期、移动、生成、池和升级
│           ├── presentation.rs       # 2.5D 镜头与场景
│           ├── presentation/weapons.rs
│           ├── ui.rs                 # HUD、暂停与结算
│           └── ui/                   # 武器槽、升级和性能面板
└── crates/                           # 保留 Rust 惯例名称，内部按依赖分层
    ├── survivors_core/               # 通用基础算法与逻辑组件
    │   ├── Cargo.toml
    │   ├── README.md
    │   ├── examples/headless.rs
    │   └── src/                      # 按能力编译：移动、空间、武器、池、伤害、成长、波次、掉落、配置
    ├── survivors_gameplay/           # 战斗组合、构筑装备、局外成长与可选对局控制
    ├── survivors_presentation/       # 2.5D 映射、镜头、模型、粒子、反馈、声音、滚动
    └── survivors_tools/              # 性能采样、报告、门槛与内容编辑工具
```

依赖单向：`presentation → gameplay → core`，`tools → core`；app 可直接依赖这四个库，core 不反向依赖上层。完整边界与接入约定见 [ARCHITECTURE.md](docs/ARCHITECTURE.md)。

基座 P0–P2 后续建设见 [FOUNDATION.md](docs/FOUNDATION.md)：已补设置校验、调度集合、模型加载诊断、通用索敌与命中记录、对象池预算、表现插值和性能报告对比。另有 [独立宿主示例](checks/starter_host/README.md)，提供纯逻辑、2D 和 2.5D 三个入口。

配置化框架迁移见 [FRAMEWORK.md](docs/FRAMEWORK.md)：成长事务、稳定内容 ID、被动构筑、装备目录与进化机制、对局控制已进一步下沉到 gameplay。UI 通过请求调用库，不直接扣货币或改成长等级；[独立框架宿主](checks/framework_host/README.md) 使用自己的配置，不依赖当前游戏。地图、敌人、Boss 和部分调度仍在 app，尚未全部迁出。

## 武器与成长

默认四个武器槽，开局装备手枪和一把环绕刀片。升级候选同时包含武器和被动属性：未装备武器可占用空槽解锁，已有武器提升一级；满槽不再提供新武器，满级武器不再出现。

另有四种五级自动技能，通过升级解锁，不占武器槽。尚未学会攻击技能时，每次升级的首个候选保证是一种可选攻击技能；之后恢复正常随机候选。技能栏显示等级、冷却和护盾剩余量，升级卡显示下一等级的实际数值。

| 技能 | 战斗效果 |
| --- | --- |
| CHAIN LIGHTNING | 自动索敌，逐级增加到 7 个连锁目标，跳跃伤害衰减 |
| FROST NOVA | 周身范围伤害，造成 40% 减速，升级扩大范围和持续时间 |
| METEOR | 锁定近处敌人造成范围爆炸并叠加燃烧 |
| WARD | 周期补满 20 至 60 点护盾，先吸收减伤后的伤害，再扣生命 |

技能等级和效果定义位于 `framework.ron` 的 `skills` 段，通用技能机制通过 gameplay 的 `skills` feature 复用，视觉反馈通过 presentation 的 `skill-fx` 复用。Haste 同样缩短技能冷却；暂停不推进技能时钟，重新开始清空局内技能和护盾。技能配置下一局生效，旧配置没有 `skills` 段时保持无新增技能，现有跨局存档格式不变。

`assets/config/framework.ron` 保存角色条件与效果、局外升级价格与上限、结算奖励、任务、被动升级和属性边界。新增再生、护甲、吸血和冲击波四种被动能力；场外可升级生命、伤害、护甲、恢复、拾取范围和移速。五个单阶段跨局任务依据已结算数据完成，另有一个两阶段任务；每阶段奖励仅可领取一次。候选不足三项时只展示有效项，不重复填充；选择请求带版本号，拒绝过期点击。

档案 v4 自动兼容旧版货币、角色和升级，购买、领取、修改设置时自动保存，并保留备份。存档覆盖跨局进度，不包含中途战斗续玩。绿色十字是回血道具，满血时留在地上。敌人超过动画预算后使用共享静态角色网格，保留外形和纹理，不再因正常性能降级变成圆柱。

战斗粒子已接入开火、普通命中、暴击、玩家受伤、敌人死亡、经验拾取、回血、升级和冲击波。效果随表现时钟暂停，回菜单或重开时清理；仅提供视觉反馈，不改变伤害、拾取或成长。可复用粒子系统位于 `survivors_presentation` 的 `particles` feature，应用层只负责事件映射。

| 武器 | 行为 | 等级上限 |
| --- | --- | --- |
| PISTOL | 自动索敌射击 | 4 |
| BLADES | 环绕接触伤害 | 4 |
| SCATTERGUN | 近距离扇形散射 | 4 |
| NOVA | 周期放射弹幕 | 4 |

`apps/deadwatch/assets/config/weapons.ron` 定义稳定 ID、名称、初始装备和逐级伤害、数量、冷却。可以用现有 Projectile/Aimed、Projectile/Radial、Orbital 行为增添武器定义；全新的行为类型仍需编写系统。每个武器独立冷却，升级不占额外槽位，重开恢复初始装备。底部 HUD 显示装备、等级与弹丸武器冷却。

武器满级后，满足被动条件会自动进化：手枪 + Power 2、刀片 + Magnet 2、散弹枪 + Multishot 2、Nova + Haste 2。配方在 `evolution` 字段配置。Nova 施加燃烧，刀片施加减速；两者都达到 2 级时，燃烧对减速目标增加 25% 伤害。护甲、抗性、暴击与击退在表现层之外计算。

默认 10 波结束后出现 Boss；Boss 有追击、蓄力、冲刺和恢复阶段，低血量加速，真正击杀后进入胜利结算。完成一局解锁 Runner（移速 +15%），胜利解锁 Medic（生命 +25）。结算奖励货币，局外生命升级最多 20 级，每级 +5，角色和局外数值下一局生效。

档案保存在系统用户数据目录，通过 `directories::ProjectDirs` 定位，不放进仓库。存档包含版本、迁移和上一份有效备份；损坏且无法恢复的档案进入只读状态，新版本档案不会被旧版本覆盖。回放和压测不会发放局外奖励。

档案 v3 自动迁移旧 v1/v2 的货币、角色、生命等级与设置。购买和结算先保存再提交内存；保存失败后暂停写入，防止内存与磁盘成长不一致。结算凭据与奖励一起存储，防止同一档案重复结算；该机制只支持单写入者，不等于云存档或中途续局。

武器配置在启动及每次重载时校验重复 ID、未知初始装备、槽位容量、空等级表和非法数值。

经验累计已接入基础库 `Experience`，使用 `gameplay.ron` 的 `progression` 配置。默认每次升级消耗 30、48、60、72……经验，等级安全上限为 1000000，可调整为更低的产品上限；达到上限后经验条显示 `XP MAX`，不再累计升级选择。缺少该配置段的旧文件使用默认曲线，非法或溢出的曲线会被拒绝，曲线变更下一局生效。

## 配置生效范围

编辑 `apps/deadwatch/assets/config/gameplay.ron` 或 `weapons.ron`，在启用 `hot-reload` 的构建中保存后触发校验。语法错误、未知字段、非法数值和不合法的关联参数会被拒绝，并记录日志；当前局继续使用最近有效配置，不会被半份文件覆盖。

| 生效时机 | 配置 |
| --- | --- |
| 当前局 | 玩家移速、接触无敌时间、拾取参数、刷怪参数、空间网格大小、敌人基础数值 |
| 当前局 | 同 ID 且同行为类型的武器名称、伤害、冷却、数量；弹丸速度、寿命、范围、散布；刀片角速度和环绕距离；弹丸预算 |
| 下一局 | 玩家初始生命与碰撞尺寸、敌人尺寸、成长曲线、波次、种子 |
| 下一局 | 武器 ID、列表顺序、槽位、初始装备、等级表长度、行为类型、射击模式、碰撞尺寸 |
| 下一局 | framework.ron 的角色、局外成长、奖励和被动构筑定义 |

等级表长度改变时，该武器整张等级表留到下一局。若新旧字段合并后不满足校验，本次该文件的变更整份留到下一局。局内热更新仍按文件处理；下一局的待应用配置会合并校验后一起提交，包括进化关联和档案兼容性，不兼容时保留当前配置。

已生成的敌人、弹丸和回血物保留生成时数值；新生成的实体使用新数值。新冷却在下一次触发时使用，当前倒计时不重置；降低活动预算不会删除已有实体，而是限制后续生成。暂停或升级后继续不算新的一局。下一局应用完整快照时，武器槽 HUD 和共享网格同步更新。

## 性能与边界

性能优化的实现、采样口径与待验收项见 [PERFORMANCE.md](docs/PERFORMANCE.md)。已接入可复用敌群分离、障碍物空间树、临时缓冲复用、模型选择限频、低频录像校验和性能门槛。粒子接入后完成了本机 300 敌人档的 90 秒运行检查，但尚无控制变量对比，不能据此量化优化收益或粒子自身开销。

- 逻辑坐标以 `WorldPosition(Vec2)` 和 `Facing(Vec2)` 为准，游戏规则、core 和 gameplay 不依赖 Transform。
- 表现层负责将 `(x, y)` 映射到 `(x, height, -y)`，并维护独立的共享网格和材质。
- 移动与碰撞固定 60 Hz，邻近索敌和命中使用空间哈希，空场景索敌重试限制为 20 Hz。
- 所有武器共用一个弹丸池；默认最多 256 个活动弹丸、每把武器每轮最多 16 发。每固定步最多新建 64 个弹丸实体，并另以每步最多 16 个实体预热空闲池。整轮齐射放不下时等待，不累计补射。
- 玩家和敌人可使用固定步位置插值，相机跟随显示位置；这会增加一个固定步的显示延迟，不改变模拟、碰撞或伤害。瞬移通过逻辑层的 `teleport_position` 同步重置历史位置。
- 敌人、弹丸、经验和回血物复用实体，远距离物体回收，Boss 不因距离回收。活动经验默认最多 1024 个、回血物 64 个、存活 90 秒；过期或超预算经验合并保留数值。每秒裁剪空闲池，活动预算和池容量独立。
- 大范围空间查询自动改为遍历已有格子，避免枚举海量空格子；非有限坐标不进入索引。候选顺序不保证稳定，精确距离仍由游戏检查。
- 普通经验拾取 O(1)，跨多级时使用整数二分而非逐级循环，累计使用 `u64` 并限制溢出。权重掉落表和结果缓冲区复用，不在每次掉落时重建表。
- 粒子共用一个批次实体、网格、材质和径向透明贴图；默认最多 768 个活动粒子，每帧最多新增 160 个，超预算或远距离效果直接丢弃，不积压补播。粒子随机数独立于战斗和录像。
- 自动技能仅在冷却到期时查询现有空间索引，无目标时 100 ms 后重试；选敌和结果缓冲复用。基础库连锁最多命中 8 个不同目标，范围技能每次最多命中 64 个最近目标；选敌按稳定 ID 打破距离平局。新增技能后的高负载性能尚未单独验收。
- F3 显示帧率、帧耗时、P95/P99、模拟耗时、实体、对象池、网格占用，以及粒子活动量、峰值和丢弃批次数；武器 HUD 以 10 Hz 刷新。
- 伤害统一经过基础库 `DamageRequest` / `DamageApplied`，按实际扣血量统计，拒绝非有限或非正伤害及死亡目标。阵营、接触无敌和碰撞判定仍由游戏负责。普通敌人概率掉血包、精英必掉；满血不消耗血包，死亡后不能靠拾取复活。
- 每波 30 秒，休整 5 秒，每三波一个精英。
- 波次时序使用基础库的 `f64` 时间线，不积压补刷。普通敌人必掉经验并按 1/18 概率回血，精英必掉两者；概率变更后自动更新缓存掉落表。
- Parry 负责连续碰撞和障碍滑动；反向寻路场为敌群共享，目标格变化后限频更新。模型和逻辑碰撞尺寸分离。
- 完整骨骼模型最多 48 个，远处使用低成本替身。地图遮挡玩家时淡化墙体；模型、贴图和动画已经本地打包，许可见 [资源说明](apps/deadwatch/assets/models/ATTRIBUTION.md)。当前美术是开发资源，不是最终僵尸主题美术。
- 录像记录固定步输入、升级选择、配置与角色快照，使用独立模拟编号、构建指纹和检查点。仅支持同构建回放，状态分歧会暂停；不是跨版本或跨平台确定性承诺。
- 源码单文件保持 500 行以内。

## 基础库复用

其他 Bevy 项目可以直接引用：

```toml
[dependencies]
bevy = { version = "0.19.1", default-features = false, features = ["std"] }
survivors_core = { path = "../bevy-rouge/crates/survivors_core", default-features = false, features = ["movement", "spatial", "weapons"] }
```

库默认只包含二维逻辑组件、生命值 damage/heal 和固定步长插件。其他能力用 Cargo features 按需编译，包括 `collision`、`navigation`、`flow-navigation`、`stats`、`effects`、`persistence`、`input`、`replay`、`metrics`；完整能力表见 [基础库 README](crates/survivors_core/README.md)。`flow-navigation` 自动包含 `navigation` 与 `collision`，`loot` 自动包含 `random`，`hot-reload` 自动包含 `config`。当前游戏显式选择所需能力，不做运行时启停。

通用池只负责实体复用、释放和裁剪；通用伤害管线只负责扣血和结果消息；core 配置模块负责解析、校验、资源加载和类型化变更通知。流场导航组合负责静态障碍绕行与运动约束，回放游标负责帧/选择/检查点进度。gameplay 的可选模块进一步提供构筑、装备进化、局外成长、对局控制和生成节奏；具体数值、内容、敌人、资源、UI 与插件装配由 app 提供。这些组合机制不反向塞进 core。

成长模块负责等级曲线与经验进度，波次模块负责阶段时序和周期判断，掉落模块负责权重抽样与必掉/概率组合。升级选项、精英定义和具体掉落物仍由游戏决定。新能力均已接入当前游戏，另有 [无渲染组合示例](crates/survivors_core/examples/simulation.rs) 可供其他项目参考。

接入与调度说明见 [基础库 README](crates/survivors_core/README.md)，可编译的最小示例见 [headless.rs](crates/survivors_core/examples/headless.rs)。注册核心插件后，由宿主把 `integrate_velocity` 添加到受 Playing 状态控制的 FixedUpdate。

需要更完整的能力时，可额外选择上层库，默认 features 同样为空：

| 库 | 可选 features | 接入说明 |
| --- | --- | --- |
| `survivors_gameplay` | `weapons`、`pickups`、`targeting`、`attacks`、`content`、`metagame`、`quests`、`abilities`、`skills`、`builds`、`loadouts`、`session`、`director` | [玩法库](crates/survivors_gameplay/README.md) |
| `survivors_presentation` | `view`、`interpolation`、`sprite-view`、`models`、`ability-fx`、`particles`、`skill-fx`、`feedback`、`audio`、`ui` | [表现库](crates/survivors_presentation/README.md) |
| `survivors_tools` | `diagnostics`、`render-timing`、`content` | [工具库](crates/survivors_tools/README.md) |

模型路径、动画名、表现时钟、声音设置和诊断计数由宿主传入。无需依赖本游戏 app；可组合的独立宿主见 [layer_host](checks/layer_host/src/main.rs)。

## 开发检查

```bash
cargo fmt --all
cargo check --workspace --all-targets
cargo check --workspace --all-targets --all-features
cargo check -p survivors_core --all-targets --no-default-features
cargo check -p survivors_core --all-targets --all-features
cargo check -p survivors_core --example headless --features movement,spatial,weapons
cargo check -p survivors_core --example simulation --features progression,waves,loot
cargo check --manifest-path checks/core_host/Cargo.toml --target-dir target
cargo check --manifest-path checks/layer_host/Cargo.toml --target-dir target
cargo check --manifest-path checks/framework_host/Cargo.toml --target-dir target
cargo check --manifest-path checks/starter_host/Cargo.toml --bin headless --target-dir target
cargo check --manifest-path checks/starter_host/Cargo.toml --bin flat --features flat --target-dir target
cargo check --manifest-path checks/starter_host/Cargo.toml --bin angled --features angled --target-dir target
bash checks/check-layers.sh
cargo clippy --workspace --all-targets --all-features -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps
```

CI 包含格式、Clippy、测试、单向依赖检查及各库的 feature 编译和文档矩阵，避免工作区特性合并掩盖缺失依赖。依赖检查脚本需 `jq` 和 `rg`，从仓库根目录运行。本轮 crates 提取已通过 184 项全 feature 工作区测试、Clippy、格式、分层检查、API 文档及独立 core/layer/framework/starter 宿主；这不等于所有历史功能或各平台均完成运行验收。

## 内容与诊断

以下是使用入口，不代表本轮已执行运行验收：

```bash
# 内容校验和名义 DPS / 波次 / 掉落预览，不启动窗口
cargo run -- content validate apps/deadwatch/assets/config
cargo run -- content preview apps/deadwatch/assets/config
# JSON Pointer 编辑，输出目录必须不存在，不覆盖原配置
cargo run -- content set apps/deadwatch/assets/config /weapons/weapons/0/levels/0/damage 22 /tmp/deadwatch-content-v2
# 录像在结算或正常退出时保存，上限 30 分钟；使用同一构建回放
cargo run -- --record /tmp/deadwatch-replay.json
cargo run -- --replay /tmp/deadwatch-replay.json
# CSV 时间序列，退出时写入；帧与模拟耗时都排除前 5 秒
cargo run --release -- --perf-report /tmp/deadwatch-performance.csv
# 90 秒自动压测，low / medium / high 对应 300 / 600 / 1000 敌人预算
cargo run --release -- --benchmark high --perf-report /tmp/deadwatch-high.csv
# 可选渲染分项计时；GPU 数据是否可用取决于平台
cargo run --release --features render-timing -- --benchmark high --perf-report /tmp/deadwatch-render.csv
# 示例门槛不是已验收的性能目标；样本/负载不足或超标以非零退出码结束
cargo run --release -- --benchmark high --perf-report /tmp/deadwatch-gated.csv --perf-limits docs/performance-limits.example.json
# 比较用采样增加机器标签，生成 CSV 和 .capture.json
cargo run --release -- --benchmark high --perf-report /tmp/deadwatch-candidate.csv --perf-machine workstation-a
# 只读取两份已采集报告，比较条件和样本不足也会失败
cargo run -- perf compare /tmp/deadwatch-base.csv.capture.json /tmp/deadwatch-candidate.csv.capture.json docs/performance-comparison.example.json
```

录像期间配置发生变化会使本次录像失效；回放期间禁用磁盘配置更新。录像每 60 个模拟步生成检查点，保存时补齐末尾检查点。CSV 包含时间、帧耗时分位数、模拟及各阶段 CPU P95、活动实体与邻居候选数量、样本量和构建指纹。压测会关闭垂直同步并自动移动、选择升级，不表示目标机器已达到某个帧率。

独立宿主位于 `checks/core_host` 和 `checks/layer_host`，内部打包和发布边界见 [RELEASE.md](docs/RELEASE.md)。最终主题美术、平衡性、跨平台运行以及性能基线仍须实际验收。

`checks/starter_host` 提供可作为新项目起点的三种宿主源码；目前仅做编译检查，没有启动示例。报告比较要求相同机器标签、GPU/后端、分辨率、构建模式、features、内容和负载，具体口径见 [性能文档](docs/PERFORMANCE.md)。
