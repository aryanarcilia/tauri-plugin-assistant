# tauri-plugin-assistant — Product Requirements

> **Plugin name:** `tauri-plugin-assistant`
> **Platform:** iOS only (`#[cfg(target_os = "ios")]`)
> **Minimum iOS:** 16.0 (required for App Intents framework)
> **Intended consumers:** Any Tauri 2 mobile app
> **Status:** Specification — v1.0

---

## 1. Mục đích & Phạm vi

Plugin cung cấp 2 iOS capabilities dưới dạng thư viện tái sử dụng cho bất kỳ Tauri app nào:

| Feature | Apple API | Mô tả |
|---|---|---|
| **App Shortcuts** | App Intents (iOS 16+) | Expose base Swift types để app define intents của riêng mình; plugin cũng ship sẵn 1 built-in `OpenURLIntent` dùng được ngay |
| **Spotlight Indexing** | Core Spotlight | Runtime API (JS invoke commands) để index bất kỳ nội dung nào vào iOS Spotlight |

**Ngoài phạm vi plugin:**
- Logic nghiệp vụ cụ thể của từng app (intents, loại dữ liệu, UI)
- postMessage bridge giữa iframe và React shell (trách nhiệm của app)
- Deep link handling (do `tauri-plugin-deep-link` đảm nhận — có sẵn)

---

## 2. Pre-conditions

App **bắt buộc** phải đáp ứng các điều kiện sau trước khi tích hợp plugin:

### 2.1 `tauri-plugin-deep-link` đã được cài và cấu hình

Plugin này phụ thuộc hoàn toàn vào `tauri-plugin-deep-link` để nhận deep link URL khi Siri hoặc Spotlight mở app. Nếu chưa có, plugin sẽ compile được nhưng **intents sẽ không hoạt động** (app mở nhưng không navigate đến đúng màn hình).

**Kiểm tra nhanh — app đã setup deep-link chưa:**

```toml
# src-tauri/Cargo.toml — phải có dòng này
tauri-plugin-deep-link = "..."
```

```rust
// src-tauri/src/lib.rs — phải có dòng này
.plugin(tauri_plugin_deep_link::init())
```

```json
// tauri.conf.json — phải có block này với scheme của app
"plugins": {
  "deep-link": {
    "mobile": [{ "scheme": ["myapp"], "appLink": false }]
  }
}
```

Nếu chưa có, xem hướng dẫn setup tại: https://v2.tauri.app/plugin/deep-linking/

### 2.2 App JS layer phải lắng nghe deep link event

Không phải trách nhiệm của plugin này, nhưng nếu thiếu bước này thì Siri/Spotlight sẽ mở được app nhưng không có gì xảy ra tiếp theo.

```typescript
// Đâu đó trong app (e.g. App.tsx hoặc useEffect)
import { onOpenUrl } from "@tauri-apps/plugin-deep-link";

onOpenUrl((urls) => {
  const url = new URL(urls[0]);
  // App tự parse URL và xử lý navigation
  // Ví dụ: navigate đến url.pathname + url.searchParams
});
```

### 2.3 iOS minimum deployment target ≥ 16.0

App Intents framework yêu cầu iOS 16+. Kiểm tra trong Xcode target settings hoặc `tauri.ios.conf.json`.

---

## 3. Kiến trúc tổng quan

```
┌────────────────────────────────────────────────────┐
│  Tauri App (any)                                  │
│  ┌──────────────────────────────────────────────┐ │
│  │  App-specific Swift code (Xcode target)      │ │
│  │  - Conform to AssistantIntent protocol       │ │
│  │  - Define own AppShortcutsProvider           │ │
│  │  - Call SpotlightManager & IntentURLBuilder  │ │
│  │    (utilities from this plugin)              │ │
│  └──────────────────────────────────────────────┘ │
│  ┌──────────────────────────────────────────────┐ │
│  │  App JS layer                                │ │
│  │  - invoke("plugin:assistant|...")            │ │
│  └──────────────────────────────────────────────┘ │
└─────────────────────┬──────────────────────────────┘
                      │ Swift FFI / Tauri invoke
┌─────────────────────▼──────────────────────────────┐
│  tauri-plugin-assistant                           │
│  ┌── AssistantPlugin.swift     (Plugin entry)    │
│  ├── Spotlight/                                   │
│  │   └── SpotlightManager.swift  (Core Spotlight) │
│  └── AppIntents/                                  │
│      ├── AssistantIntent.swift  (base protocol)   │
│      ├── OpenURLIntent.swift    (built-in intent)  │
│      └── IntentURLBuilder.swift (URL helpers)     │
└────────────────────────────────────────────────────┘
```

---

## 3. Feature 1 — App Shortcuts (App Intents)

### 3.1 Tại sao cần code Swift phía app?

App Intents là **compile-time Swift structs** — Apple yêu cầu intents phải được compile vào binary của app. Plugin **không thể** generate intents động tại runtime.

Do đó, plugin cung cấp:

| Thành phần | Nơi sống | Ai viết |
|---|---|---|
| `AssistantIntent` protocol | Plugin Swift source | Plugin (một lần) |
| `OpenURLIntent` built-in | Plugin Swift source | Plugin (built-in) |
| `IntentURLBuilder` utility | Plugin Swift source | Plugin (một lần) |
| App-specific intents | Xcode target của **mỗi app** | Developer của app |
| `AppShortcutsProvider` | Xcode target của **mỗi app** | Developer của app |

---

### 3.2 `AssistantIntent` — Base protocol (do plugin cung cấp)

```swift
// Plugin cung cấp protocol này để app-specific intents conform
// Không bắt buộc — app có thể implement AppIntent trực tiếp
// Mục đích: chuẩn hoá cách intents tạo deep link URL

import AppIntents

/// Protocol mà các app-specific intents nên conform.
/// Đảm bảo intent luôn tạo ra 1 deep link URL chuẩn khi perform().
public protocol AssistantIntent: AppIntent {
    /// Deep link URL sẽ được mở khi intent được trigger.
    /// Ví dụ: URL(string: "myapp://search?q=hello")
    var deepLinkURL: URL { get }
}

public extension AssistantIntent {
    /// Default perform() — mở app bằng deep link, không cần app viết thêm.
    func perform() async throws -> some IntentResult {
        await UIApplication.shared.open(deepLinkURL)
        return .result()
    }
}
```

> **Điều này có nghĩa:** App chỉ cần define `var deepLinkURL: URL` và khai báo `title`, `parameters` — phần `perform()` được plugin xử lý tự động.

---

### 3.3 `OpenURLIntent` — Built-in intent (ship sẵn trong plugin)

Intent này dùng được ngay không cần app viết thêm code Swift. Phù hợp cho các use case đơn giản: mở 1 màn hình cố định.

```swift
// Plugin ships built-in intent này
@available(iOS 16.0, *)
public struct OpenURLIntent: AppIntent, AssistantIntent {
    public static var title: LocalizedStringResource = "Open App"

    @Parameter(title: "Path")
    public var path: String   // e.g. "/home", "/bookmarks", "/recent"

    public var deepLinkURL: URL {
        // Scheme được config qua plugin init options
        IntentURLBuilder.build(path: path)
    }
}
```

---

### 3.4 `IntentURLBuilder` — URL utility (do plugin cung cấp)

```swift
// Plugin cung cấp helper để build deep link URL chuẩn
public struct IntentURLBuilder {
    /// URL scheme được set một lần khi plugin init.
    /// Ví dụ: "myapp" → URL sẽ là "myapp://..."
    public static var scheme: String = "app"

    public static func build(path: String, params: [String: String] = [:]) -> URL {
        var components = URLComponents()
        components.scheme = scheme
        components.host = ""
        components.path = path
        if !params.isEmpty {
            components.queryItems = params.map { URLQueryItem(name: $0.key, value: $0.value) }
        }
        return components.url!
    }
}
```

---

### 3.5 Cách app define intent riêng (hướng dẫn cho consumer)

App developer **thêm Swift file vào Xcode target** (không phải plugin), ví dụ:

```swift
// File: MyApp/AppIntents/SearchIntent.swift  (trong Xcode target của app)
import AppIntents
import TauriPluginAssistant   // import plugin

@available(iOS 16.0, *)
struct SearchIntent: AssistantIntent {
    static var title: LocalizedStringResource = "Search in MyApp"

    @Parameter(title: "Keyword") var keyword: String

    var deepLinkURL: URL {
        IntentURLBuilder.build(path: "/search", params: ["q": keyword])
    }
    // perform() tự động handle bởi AssistantIntent default implementation
}

// File: MyApp/AppIntents/MyAppShortcuts.swift  (trong Xcode target của app)
@available(iOS 16.0, *)
struct MyAppShortcuts: AppShortcutsProvider {
    static var appShortcuts: [AppShortcut] {
        AppShortcut(
            intent: SearchIntent(),
            phrases: ["Search \(\.$keyword) in \(.applicationName)"]
            // Bắt buộc: phrase phải chứa \(.applicationName)
        )
    }
}
```

---

### 3.6 Plugin init options — cấu hình URL scheme

App truyền URL scheme vào lúc init plugin (Rust side) để `IntentURLBuilder` biết dùng scheme nào:

```rust
// src-tauri/src/lib.rs của app
.plugin(tauri_plugin_assistant::Builder::new()
    .url_scheme("myapp")   // Cấu hình 1 lần — IntentURLBuilder.scheme = "myapp"
    .build())
```

---

### 3.7 Flow khi Siri trigger intent

```
1. User: "Hey Siri, [intent phrase]"
2. iOS → intent.perform() được gọi
3. perform() gọi UIApplication.open(deepLinkURL)
   ví dụ: myapp://search?q=hello
4. tauri_plugin_deep_link nhận URL (có sẵn trong app)
5. App JS layer parse URL → xử lý theo logic riêng của app
```

Plugin **không** emit event về JS hay postMessage vào iframe — đó là trách nhiệm của app.  
Plugin chỉ đảm bảo deep link URL được mở đúng cách.

---

## 4. Feature 2 — Spotlight Indexing

Feature này **hoàn toàn runtime** — không cần app viết Swift code thêm. App gọi JS invoke commands trực tiếp.

### 4.1 SpotlightItem schema

```typescript
// TypeScript — exported từ plugin dist-js/index.d.ts
export interface SpotlightItem {
  /** Unique identifier — stable, dùng để update/delete sau này */
  id: string;

  /** Tiêu đề — dòng đầu trong kết quả Spotlight */
  title: string;

  /** Mô tả ngắn — dòng thứ 2 trong kết quả Spotlight */
  description?: string;

  /**
   * Deep link URL đầy đủ mở khi user tap kết quả
   * Plugin lưu nguyên giá trị này vào CSSearchableItem.userInfo["url"]
   * App tự xử lý URL này khi nhận qua tauri_plugin_deep_link
   * Ví dụ: "myapp://documents/abc-123"
   */
  deepLinkUrl: string;

  /** Keywords bổ sung để Spotlight match — không hiển thị */
  keywords?: string[];

  /** Tên domain để nhóm items — nên là bundle ID của app */
  domainIdentifier?: string;

  /** Ngày tạo/publish ISO 8601 — dùng để sort */
  contentDate?: string;

  /** Đặt true nếu muốn Apple index công khai (mặc định false) */
  isPublic?: boolean;
}
```

### 4.2 Invoke commands (JS → Plugin)

```typescript
// Plugin exports 4 functions này

/** Index 1 item ngay lập tức */
invoke("plugin:assistant|index_spotlight_item", { item: SpotlightItem }): Promise<void>

/** Index nhiều items — plugin xử lý async theo batch của Apple */
invoke("plugin:assistant|index_spotlight_batch", { items: SpotlightItem[] }): Promise<void>

/** Xoá 1 item theo id */
invoke("plugin:assistant|deindex_spotlight_item", { id: string }): Promise<void>

/** Xoá toàn bộ items của app (theo domainIdentifier hoặc xoá tất cả) */
invoke("plugin:assistant|clear_spotlight_index", { domainIdentifier?: string }): Promise<void>
```

### 4.3 Flow khi user tap kết quả Spotlight

```
1. User search keyword trong Spotlight
2. Kết quả từ app xuất hiện (item đã index trước đó)
3. User tap → iOS gọi openURL với giá trị deepLinkUrl đã lưu
4. tauri_plugin_deep_link (có sẵn trong app) nhận URL
5. App JS layer tự xử lý URL — plugin không can thiệp
```

### 4.4 Giới hạn kỹ thuật

| Constraint | Giá trị | Ghi chú |
|---|---|---|
| Expiry | 30 ngày | Items không được tương tác sẽ tự expire |
| Batch size khuyến nghị | ≤ 500 items/lần | Tránh block main thread |
| `isPublic` | Mặc định `false` | Chỉ set `true` nếu nội dung không nhạy cảm |
| Thread safety | `SpotlightManager` dispatch sang background queue | Không block UI |

---

## 5. Cấu trúc file plugin

```
tauri-plugin-assistant/
├── Cargo.toml
├── build.rs
├── package.json
├── src/
│   ├── lib.rs              # init(), Builder struct, url_scheme config
│   ├── commands.rs         # Rust command handlers (iOS only)
│   └── models.rs           # Shared structs (SpotlightItem, etc.)
├── ios/
│   └── Sources/
│       └── AssistantPlugin/
│           ├── AssistantPlugin.swift      # Tauri Plugin entry point
│           ├── AppIntents/
│           │   ├── AssistantIntent.swift  # Base protocol
│           │   ├── OpenURLIntent.swift    # Built-in generic intent
│           │   └── IntentURLBuilder.swift # URL builder utility
│           └── Spotlight/
│               └── SpotlightManager.swift # Core Spotlight CRUD
└── dist-js/
    ├── index.js
    ├── index.cjs
    └── index.d.ts
```

---

## 6. Rust layer

### lib.rs

```rust
use tauri::{plugin::{Builder, TauriPlugin}, Runtime};

pub struct AssistantPluginBuilder {
    url_scheme: String,
}

impl AssistantPluginBuilder {
    pub fn new() -> Self {
        Self { url_scheme: "app".into() }
    }

    pub fn url_scheme(mut self, scheme: &str) -> Self {
        self.url_scheme = scheme.into();
        self
    }

    pub fn build<R: Runtime>(self) -> TauriPlugin<R> {
        #[cfg(target_os = "ios")]
        {
            Builder::new("assistant")
                .invoke_handler(tauri::generate_handler![
                    commands::index_spotlight_item,
                    commands::index_spotlight_batch,
                    commands::deindex_spotlight_item,
                    commands::clear_spotlight_index,
                ])
                .setup(move |app, _api| {
                    // Pass url_scheme to Swift side via plugin config
                    Ok(())
                })
                .build()
        }
        #[cfg(not(target_os = "ios"))]
        {
            // No-op on Android / other platforms
            Builder::new("assistant").build()
        }
    }
}

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    AssistantPluginBuilder::new().build()
}
```

---

## 7. TypeScript API (dist-js/index.d.ts)

```typescript
import { invoke } from "@tauri-apps/api/core";

export interface SpotlightItem {
  id: string;
  title: string;
  description?: string;
  deepLinkUrl: string;
  keywords?: string[];
  domainIdentifier?: string;
  contentDate?: string;
  isPublic?: boolean;
}

export async function indexSpotlightItem(item: SpotlightItem): Promise<void> {
  return invoke("plugin:assistant|index_spotlight_item", { item });
}

export async function indexSpotlightBatch(items: SpotlightItem[]): Promise<void> {
  return invoke("plugin:assistant|index_spotlight_batch", { items });
}

export async function deindexSpotlightItem(id: string): Promise<void> {
  return invoke("plugin:assistant|deindex_spotlight_item", { id });
}

export async function clearSpotlightIndex(domainIdentifier?: string): Promise<void> {
  return invoke("plugin:assistant|clear_spotlight_index", { domainIdentifier });
}
```

---

## 8. Cách app tích hợp plugin (step-by-step)

### Bước 1 — Thêm dependency

```toml
# src-tauri/Cargo.toml
[dependencies]
tauri-plugin-assistant = { path = "../plugins/tauri-plugin-assistant" }
```

### Bước 2 — Đăng ký plugin trong lib.rs

```rust
// src-tauri/src/lib.rs
use tauri_plugin_assistant;

.plugin(tauri_plugin_assistant::AssistantPluginBuilder::new()
    .url_scheme("myapp")   // URL scheme của app
    .build())
```

### Bước 3 — Thêm URL scheme vào Info.plist

> **Nếu app đã dùng `tauri-plugin-deep-link`:** Bước này **không cần làm**.  
> `tauri-plugin-deep-link` tự inject `CFBundleURLTypes` vào `Info.plist` lúc build dựa trên cấu hình trong `tauri.conf.json`:
> ```json
> "plugins": { "deep-link": { "mobile": [{ "scheme": ["myapp"] }] } }
> ```
> Chỉ cần đảm bảo `url_scheme` khi init plugin trùng với scheme đã khai báo ở đây.

Nếu app **chưa dùng** `tauri-plugin-deep-link`, thêm thủ công vào `Info.plist`:

```xml
<key>CFBundleURLTypes</key>
<array>
  <dict>
    <key>CFBundleURLSchemes</key>
    <array><string>myapp</string></array>
    <key>CFBundleURLName</key>
    <string>com.example.myapp</string>
  </dict>
</array>
```

Dù sao, `NSUserActivityTypes` vẫn phải thêm thủ công — key này **không** được `tauri-plugin-deep-link` xử lý:

```xml
<key>NSUserActivityTypes</key>
<array>
  <string>com.apple.corespotlightitem</string>
</array>
```

### Bước 4 — Thêm capabilities

```json
// src-tauri/capabilities/default.json hoặc ios.json
{
  "permissions": [
    "assistant:allow-index-spotlight-item",
    "assistant:allow-index-spotlight-batch",
    "assistant:allow-deindex-spotlight-item",
    "assistant:allow-clear-spotlight-index"
  ]
}
```

### Bước 5 — (Tùy chọn) Define App Intents trong Xcode

> App Intents là compile-time — bắt buộc phải thêm Swift files trực tiếp vào Xcode target.

#### Vị trí đặt file

Tạo folder `AppIntents/` **bên ngoài** thư mục `gen/` để tránh bị CI overwrite:

```
src-tauri/
├── gen/apple/          ← KHÔNG đặt file ở đây (CI regenerates)
├── ios-extensions/     ← Tạo folder này (tracked in git)
│   └── AppIntents/
│       ├── MyIntents.swift          # Các intent structs
│       └── MyAppShortcuts.swift     # AppShortcutsProvider
└── src/
    └── lib.rs
```

**Sau đó thêm vào Xcode target:**
1. Mở Xcode → mở file `src-tauri/gen/apple/<AppName>.xcodeproj`
2. Trong Project Navigator: chuột phải vào group tên app → **Add Files to "[AppName]"**
3. Chọn folder `src-tauri/ios-extensions/AppIntents/`
4. Tick **"Create groups"** và **"Add to targets: [AppName]_iOS"**

> **Lưu ý CI:** File Swift vẫn tồn tại vì nằm ngoài `gen/`, nhưng Xcode project reference (`project.pbxproj`) có thể bị reset khi CI chạy `tauri ios init`. Cần thêm bước re-add vào `project.yml` hoặc patch trong `ci-setup-app.sh` nếu dùng CI.

---

#### Sample files — Copy và điều chỉnh theo app

**Trường hợp 1: Intent không có parameter (mở màn hình cố định)**

```swift
// src-tauri/ios-extensions/AppIntents/OpenFixedScreenIntent.swift
import AppIntents
import TauriPluginAssistant

/// Mở một màn hình cố định trong app (không cần user nhập gì)
/// Ví dụ: mở trang favourites, trang history, trang home
@available(iOS 16.0, *)
struct OpenFavouritesIntent: AssistantIntent {
    static var title: LocalizedStringResource = "Open Favourites"
    static var description = IntentDescription("Open your saved favourites in the app")

    // Không có @Parameter — intent không cần input từ user

    var deepLinkURL: URL {
        // Thay "myapp" bằng scheme của app, "/favourites" bằng path thực tế
        IntentURLBuilder.build(path: "/favourites")
    }
    // perform() được xử lý tự động bởi AssistantIntent protocol
}
```

**Trường hợp 2: Intent với 1 parameter String (tìm kiếm)**

```swift
// src-tauri/ios-extensions/AppIntents/SearchIntent.swift
import AppIntents
import TauriPluginAssistant

/// Tìm kiếm trong app bằng từ khoá
@available(iOS 16.0, *)
struct SearchIntent: AssistantIntent {
    static var title: LocalizedStringResource = "Search"
    static var description = IntentDescription("Search for content in the app")

    @Parameter(title: "Keyword", description: "What to search for")
    var keyword: String

    var deepLinkURL: URL {
        // Thay path và param key theo routing của web app
        IntentURLBuilder.build(path: "/search", params: ["q": keyword])
    }
}
```

**Trường hợp 3: Intent với Enum parameter (lọc theo loại)**

```swift
// src-tauri/ios-extensions/AppIntents/SearchByTypeIntent.swift
import AppIntents
import TauriPluginAssistant

/// Enum các loại — thay bằng loại dữ liệu thực tế của app
@available(iOS 16.0, *)
enum ContentType: String, AppEnum {
    case all      = "all"
    case recent   = "recent"
    case popular  = "popular"
    // Thêm cases theo nghiệp vụ của app...

    static var typeDisplayRepresentation: TypeDisplayRepresentation {
        TypeDisplayRepresentation(name: "Content Type")
    }
    static var caseDisplayRepresentations: [ContentType: DisplayRepresentation] {
        [
            .all:     DisplayRepresentation(title: "All"),
            .recent:  DisplayRepresentation(title: "Recent"),
            .popular: DisplayRepresentation(title: "Popular"),
        ]
    }
}

@available(iOS 16.0, *)
struct SearchByTypeIntent: AssistantIntent {
    static var title: LocalizedStringResource = "Browse by Type"
    static var description = IntentDescription("Browse content filtered by type")

    @Parameter(title: "Type", default: .all)
    var contentType: ContentType

    var deepLinkURL: URL {
        IntentURLBuilder.build(path: "/browse", params: ["type": contentType.rawValue])
    }
}
```

**AppShortcutsProvider — đăng ký tất cả intents với Siri**

```swift
// src-tauri/ios-extensions/AppIntents/MyAppShortcuts.swift
import AppIntents

/// Đăng ký shortcuts để xuất hiện tự động trong:
/// - Settings > Siri & Search
/// - Shortcuts app
/// - Spotlight suggestions
@available(iOS 16.0, *)
struct MyAppShortcuts: AppShortcutsProvider {
    static var appShortcuts: [AppShortcut] {
        // QUAN TRỌNG: mỗi phrase phải chứa \(.applicationName)
        AppShortcut(
            intent: OpenFavouritesIntent(),
            phrases: [
                "Open favourites in \(.applicationName)",
                "Show my saved items in \(.applicationName)"
            ],
            shortTitle: "Favourites",
            systemImageName: "heart.fill"
        )
        AppShortcut(
            intent: SearchIntent(),
            phrases: [
                "Search \(\.$keyword) in \(.applicationName)",
                "Find \(\.$keyword) in \(.applicationName)"
            ],
            shortTitle: "Search",
            systemImageName: "magnifyingglass"
        )
        AppShortcut(
            intent: SearchByTypeIntent(),
            phrases: [
                "Browse \(\.$contentType) in \(.applicationName)"
            ],
            shortTitle: "Browse",
            systemImageName: "square.grid.2x2"
        )
    }
}
```

> **Checklist sau khi thêm files vào Xcode:**
> - [ ] Build thành công không có lỗi compile
> - [ ] `IntentURLBuilder.scheme` đã set đúng (trùng với `tauri.conf.json` deep-link scheme)
> - [ ] Mở Settings > Siri & Search > [App Name] → thấy danh sách shortcuts
> - [ ] Test bằng giọng nói: "Hey Siri, [phrase] in [App Name]"

### Bước 6 — Gọi Spotlight API từ JS

```typescript
import { indexSpotlightItem, indexSpotlightBatch } from "tauri-plugin-assistant";

// Khi user xem 1 item
await indexSpotlightItem({
  id: "doc-abc-123",
  title: "My Document Title",
  description: "Short description shown in Spotlight",
  deepLinkUrl: "myapp://documents/abc-123",
  keywords: ["keyword1", "keyword2"],
  domainIdentifier: "com.example.myapp",
});
```

---

## 9. Acceptance Criteria

### Feature 1 — App Shortcuts

- [ ] Plugin compile thành công vào bất kỳ Tauri iOS app nào
- [ ] `AssistantIntent` protocol và `IntentURLBuilder` importable trong Xcode target của app
- [ ] `OpenURLIntent` built-in hoạt động không cần app viết thêm Swift
- [ ] App-specific intent (conform `AssistantIntent`) tự động mở deep link khi trigger
- [ ] `IntentURLBuilder.build()` tạo URL đúng từ scheme đã config
- [ ] Không crash hay lỗi compile trên Android (no-op)

### Feature 2 — Spotlight

- [ ] `indexSpotlightItem` thành công và item xuất hiện trong Spotlight trong vòng 30 giây
- [ ] `indexSpotlightBatch` với 100 items hoàn thành mà không block UI thread
- [ ] Tap kết quả Spotlight mở app với đúng `deepLinkUrl` đã index
- [ ] `deindexSpotlightItem` xoá item ra khỏi kết quả Spotlight
- [ ] `clearSpotlightIndex` xoá toàn bộ items (có thể filter theo `domainIdentifier`)
- [ ] Gọi bất kỳ command nào trên Android trả về `Ok(())` mà không crash

---

## 10. Dependencies

| Dependency | Loại | Ghi chú |
|---|---|---|
| `tauri` | Rust crate | workspace dependency |
| `AppIntents` | Apple framework | iOS 16+, built-in, không cần pod |
| `CoreSpotlight` | Apple framework | iOS 9+, built-in, không cần pod |
| `tauri-plugin-deep-link` | External plugin | **Không** phải dependency của plugin này. App cần tự setup để handle deep link URLs. |
