# 将现有 CMake / ROS 2 项目接入 xpn

> 导航：[使用文档入口](README.md) ｜ 本文面向已有源码项目，说明如何在不重写构建系统的前提下添加 `xpkg.json`。字段细节见 [`06-xpkg-authoring.md`](06-xpkg-authoring.md)，CMake 与 colcon 接入契约见本文与 [`06-xpkg-authoring.md`](06-xpkg-authoring.md)。

xpn 不要求项目改用新的构建系统。接入的核心只有三步：

```text
项目根添加 xpkg.json
→ 保留/补齐现有 CMake install 或 ROS ament_package/install
→ xpn build → pack → index/resolve/bundle → install
```

## 1. 通用步骤

1. 在项目根创建 `xpkg.json`，与 `CMakeLists.txt`、`package.xml` 或 `payload/` 同级。
2. 选择正确的 `pkg_type`：库用 `shared_library`/`static_library`，程序用 `executable`，ROS 包用 `ros`，纯数据用 `resource`，聚合入口用 `meta`。
3. 确认构建产物的安装规则：CMake 用 `install(...)`，ROS 用 `install(...)` + `ament_package`。只编译不安装的文件不会进入 xpn stage。
4. 运行 `xpn build` 检查 stage，再运行 `xpn pack`。
5. 需要完整安装时继续 `index`/`resolve`/`bundle`/`install`；只交付 zxp 时到 pack 即可。

`xpkg.json` 不需要写安装前缀；部署位置由 `xprofile.json` 决定。

## 2. 现有 CMake 项目

### 2.1 目录结构

```text
my-project/
├── CMakeLists.txt
├── include/my_project/api.h
├── src/api.cpp
└── xpkg.json # 新增
```

### 2.2 xpkg.json

共享库示例（可直接复制 [`examples/xpkg/cmake-shared-library.json`](../../examples/xpkg/cmake-shared-library.json)）：

```json
{
 "spec": "xpn/4",
 "name": "my-project",
 "version": "0.1.0",
 "codename": "dev",
 "type": "xpkg",
 "pkg_type": "shared_library",
 "description": "My existing CMake library",
 "build_system": "cmake",
 "dependencies": {
 "fmt": ">=9.0.0 <10.0.0"
 }
}
```

可执行程序把 `pkg_type` 改为 `executable`，示例见 [`examples/xpkg/cmake-executable.json`](../../examples/xpkg/cmake-executable.json)。

### 2.3 CMake install 规则

xpn 的 CMake 适配器执行 `cmake --install`，因此**只有 `install(...)` 声明的文件才会进入 stage**。

共享库推荐：

```cmake
install(TARGETS my_project
 LIBRARY DESTINATION lib
 ARCHIVE DESTINATION lib
 RUNTIME DESTINATION .)

install(DIRECTORY include/ DESTINATION include)
```

可执行程序推荐：

```cmake
install(TARGETS my_app RUNTIME DESTINATION .)
```

为什么可执行程序用 `RUNTIME DESTINATION .`：使用 [`04-end-to-end-tutorials.md`](04-end-to-end-tutorials.md) 第 11.1 节的示例 profile 时，`executable` 的逻辑前缀是 `{rootdir}/sbin`，stage 根的 `my_app` 会落到 `<rootdir>/sbin/my_app`。如果现有项目安装到 `bin/`，最终会变成 `<rootdir>/sbin/bin/my_app`；此时应调整 install destination，或用 profile 的 `package_prefix_map`/`instance_prefix_map` 显式覆盖。

常见迁移检查：

- 不要用绝对 `DESTINATION`（例如 `/usr/lib`），它可能逃逸 stage；使用相对目录。
- 头文件、CMake config、pkg-config 文件都要有 `install(...)`，否则依赖方找不到。
- `find_package(...)` 保持原样；xpn 构建时会按依赖闭包把依赖 stage 加入 `CMAKE_PREFIX_PATH`。
- xpkg 的 `dependencies` 与 CMake 的 `find_package` 应保持一致；xpkg 负责 xpn 解析，CMake 负责编译期查找。
- 需要额外 CMake 参数时写 `cmake_args`，不要修改全局 CMake 缓存。

### 2.4 构建和打包

```bash
cd my-project
xpn build --in .
xpn pack --in . --arch amd64
```

`xpn build` 会生成 `xpn_out/stage/<name>/<version>/<build_id>/...` 和成功指针；`xpn pack` 读取该 stage 生成 zxp。

### 2.5 多项目工作区

已有多个 CMake 项目时，把各自的 `xpkg.json` 放在项目根，在共同源码根执行：

```bash
xpn build
xpn pack --arch amd64
xpn graph --in .
```

xpn 会递归发现所有 `xpkg.json`，按依赖拓扑序构建，并且只叠加当前项目的依赖 stage，不会把整个工作区塞进一个包。

## 3. 现有 ROS 2 包

### 3.1 目录结构

```text
my_ros_pkg/
├── CMakeLists.txt
├── package.xml
├── src/node.cpp
└── xpkg.json # 新增，和 package.xml 同级
```

### 3.2 xpkg.json

```json
{
 "spec": "xpn/4",
 "name": "my-ros-pkg",
 "version": "0.1.0",
 "codename": "dev",
 "type": "xpkg",
 "pkg_type": "ros",
 "description": "Existing ROS 2 package",
 "build_system": "colcon",
 "prerequisites": {
 "ros": "humble"
 },
 "dependencies": {
 "rclcpp": {
 "range": ">=0.0.0",
 "provider": "system",
 "environment": "ros-humble"
 }
 }
}
```

可复制 [`examples/xpkg/ros2-node.json`](../../examples/xpkg/ros2-node.json)。`pkg_type: ros` 已能推断 colcon；显式写 `build_system: colcon` 更清晰。

### 3.3 package.xml 和版本

- 现有 `package.xml` 继续作为 ROS 构建清单；xpkg 不替代它。
- `package.xml` 必须恰好包含一个 `<version>` 元素；缺失或重复会在写入前被拒绝。
- `xpn bump --in . --part patch`（或 `--set x.y.z`）会同时更新 `xpkg.json` 和 `package.xml`，两者在同一发布事务中提交；失败时一起恢复。
- `package.xml` 的构建依赖与 xpkg 的 xpn 依赖应保持一致；前者用于 colcon，后者用于 xpn 解析和安装顺序。

### 3.4 CMakeLists 要求

ROS 包仍需 `ament_package` 和正确的 `install(...)`：

```cmake
find_package(ament_cmake REQUIRED)
find_package(rclcpp REQUIRED)

add_executable(my_node src/node.cpp)
ament_target_dependencies(my_node rclcpp)
install(TARGETS my_node RUNTIME DESTINATION lib/${PROJECT_NAME})

ament_package
```

xpn 使用 `colcon build --merge-install --install-base <stage>`，colcon 已经完成安装，不需要再执行 `cmake --install`。构建后 xpn 会清理 `setup.bash`、`local_setup.*`、`.colcon_install_layout` 等工作区 overlay 文件，这些不是产品级入口。

### 3.5 产品 setup 和 meta 包

如果需要给使用者一个统一的 `setup.bash`/`setup.zsh`，不要把它塞进普通 ROS 包的 payload。使用一个 `meta` 包显式提供：

```json
{
 "spec": "xpn/4",
 "name": "my-product",
 "version": "0.1.0",
 "codename": "dev",
 "type": "xpkg",
 "pkg_type": "meta",
 "dependencies": {
 "my-ros-pkg": "^0.1.0"
 }
}
```

`meta` 的 payload 可以放 `setup.bash`/`setup.zsh`，用 `@XPN_PREFIX@` 在安装时重定位。完整示例见 [`04-end-to-end-tutorials.md`](04-end-to-end-tutorials.md) 第 7 节。

### 3.6 构建和打包

```bash
cd my_ros_pkg
xpn build --in .
xpn pack --in . --arch amd64
```

在 ROS 2 Humble 环境中，`xpn build` 会使用 colcon。ROS/ament overlay 由 `dependencies` 自动按实际变体和拓扑顺序派生并进入 `AMENT_PREFIX_PATH`，无需手工填写包版本或 `build_id`；完整 CMake package 配置解析闭包进入 `CMAKE_PREFIX_PATH`，因此原生或预编译依赖及其 `find_dependency()` 也能被解析。include 和链接要求由包导出的 targets 提供，不依赖完整闭包的全局 `CPATH`/`LIBRARY_PATH` 叠加。

## 4. 预编译库或外部构建系统

如果项目没有 CMakeLists/package.xml，只提供已经构建好的 `payload/`：

```text
foo/
├── xpkg.json
└── payload/
 ├── include/foo/foo.h
 └── lib/libfoo.so
```

使用 `pkg_type: shared_library` 和 `xpn build --in foo`；没有编译步骤时，build 会原子发布 payload 为成功 stage。预编译包应在 payload 中同时提供可重定位的 `fooConfig.cmake` 和导出 targets，使消费方可以使用 `find_package(foo CONFIG REQUIRED)`；有传递依赖时在 Config 中调用 `find_dependency()`。外部构建系统也可以先生成完整 stage，再用：

```bash
xpn pack --in foo --stage_source external_stage --in_stage /tmp/foo-install-prefix --arch amd64
```

详见 [`04-end-to-end-tutorials.md`](04-end-to-end-tutorials.md) 第 6.3 节。

## 5. 接入验收清单

在交付前至少确认：

```bash
xpn build --in .
xpn pack --in . --arch amd64
xpn index --in xpn_out/dist
xpn resolve --in xpn_out
xpn contract --in xpn_out --deployment_id demo-app --profile_mode file --in_profile /path/to/xprofile.json --out xpn_out/contract.json
xpn bundle --in xpn_out --in_profile /path/to/xprofile.json
xpn check --in <生成的>.xpse --install_root /tmp/xpn-smoke
xpn deploy --in <生成的>.xpse --install_root /tmp/xpn-smoke
xpn list --install_root /tmp/xpn-smoke
xpn undo --install_root /tmp/xpn-smoke
```

逐项检查：

- `xpn_out/stage/...` 只包含期望交付的文件，没有构建目录、测试产物或绝对路径。
- `xpn pack` 生成的 zxp 能被 `xpn unpack` 正常展开，`payload/` 路径符合预期。
- CMake 依赖方能在 stage 中找到头文件、库和 `CMakeConfig`/pkg-config 文件。
- ROS 包能在 colcon stage 中找到 `lib/`、`share/` 和 `ament` 元数据；产品 setup 由 meta 包提供。
- 安装后 `xpn list` 的版本、实例 ID、前缀和文件账正确；`undo` 能恢复。
- `xpn bump` 后 `xpkg.json` 与 `package.xml` 版本一致（ROS）。

## 6. 交付文档和 deb

将文档与 deb 一起交付的步骤见 [`09-offline-media-and-distribution.md`](09-offline-media-and-distribution.md)：`build_debs.sh` 默认生成 amd64 deb（可用 `DEB_ARCHES=arm64` 指定 arm64），与本文档、Schema 一起打包交付的方法见该文档。
