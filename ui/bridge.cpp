#include <RmlUi/Core.h>
#include <algorithm>
#include <chrono>
#include <cstdio>
#include <cstring>
#include <vector>

namespace {
using namespace Rml;

struct Clock : SystemInterface {
    double GetElapsedTime() override {
        using namespace std::chrono;
        static const auto start = steady_clock::now();
        return duration<double>(steady_clock::now() - start).count();
    }
    bool LogMessage(Log::Type type, const String& text) override {
        if (type <= Log::LT_WARNING) std::fprintf(stderr, "RmlUi: %s\n", text.c_str());
        return true;
    }
};

struct Mesh {
    Span<const Vertex> vertices;
    Span<const int> indices;
};

struct Tile {
    Vector2i origin, size;
};

struct Point {
    Vector2f position, uv;
    ColourbPremultiplied colour;
    int left, top, right, bottom;
};
static_assert(sizeof(Point) == 36);

// The document uses a fixed set of embedded images and font sizes. Keep their
// premultiplied pixels together so all geometry can be submitted in one draw.
struct Painter : RenderInterface {
    static constexpr int side = 1536;
    std::vector<byte> atlas = std::vector<byte>(side * side * 4);
    std::vector<Point> points;
    // Reserve rows 1..328 for point-sampled sprites. Fonts use linear filtering below.
    int x = 1, y = 330, row = 0;
    unsigned revision = 1;
    bool clipping = false, overflow = false;
    Rectanglei scissor{};

    Painter() { std::memset(atlas.data(), 255, 4); }

    CompiledGeometryHandle CompileGeometry(Span<const Vertex> v, Span<const int> i) override {
        return reinterpret_cast<CompiledGeometryHandle>(new Mesh{v, i});
    }
    void ReleaseGeometry(CompiledGeometryHandle h) override { delete reinterpret_cast<Mesh*>(h); }
    void EnableScissorRegion(bool enabled) override { clipping = enabled; }
    void SetScissorRegion(Rectanglei area) override { scissor = area; }

    void RenderGeometry(CompiledGeometryHandle h, Vector2f offset, TextureHandle texture) override {
        auto& mesh = *reinterpret_cast<Mesh*>(h);
        auto* tile = reinterpret_cast<Tile*>(texture);
        auto clip = clipping ? scissor : Rectanglei::FromSize({100000, 100000});
        for (int index : mesh.indices) {
            const auto& v = mesh.vertices[index];
            Vector2f uv(0.5f, 0.5f);
            if (tile) uv = Vector2f(tile->origin) + v.tex_coord * Vector2f(tile->size);
            points.push_back({v.position + offset, uv / float(side), v.colour,
                clip.Left(), clip.Top(), clip.Right(), clip.Bottom()});
        }
    }

    TextureHandle LoadTexture(Vector2i& size, const String& source) override {
        if (source == "armor") {
            size = {864, 96};
            return reinterpret_cast<TextureHandle>(new Tile{{193, 1}, size});
        }
        if (source != "icons") return 0;
        size = {192, 328};
        return reinterpret_cast<TextureHandle>(new Tile{{1, 1}, size});
    }
    TextureHandle GenerateTexture(Span<const byte> data, Vector2i size) override {
        if (x + size.x >= side) { y += row + 2; x = 1; row = 0; }
        if (y + size.y >= side || x + size.x >= side) { overflow = true; return 0; }
        auto* tile = new Tile{{x, y}, size};
        for (int i = 0; i < size.y; ++i)
            std::memcpy(atlas.data() + ((y + i) * side + x) * 4, data.data() + i * size.x * 4, size.x * 4);
        x += size.x + 2;
        row = std::max(row, size.y);
        ++revision;
        return reinterpret_cast<TextureHandle>(tile);
    }
    void ReleaseTexture(TextureHandle h) override { delete reinterpret_cast<Tile*>(h); }
};

struct Clicks : EventListener {
    String action;
    void ProcessEvent(Event& event) override {
        for (auto* e = event.GetTargetElement(); e; e = e->GetParentNode()) {
            if (e->HasAttribute("action")) {
                action = e->GetAttribute<String>("action", "");
                break;
            }
        }
    }
};

struct Interface {
    Clock clock;
    Painter painter;
    Clicks clicks;
    Context* context = nullptr;
    ElementDocument* doc = nullptr;
    Vector2i size{};
};
Interface* ui;
}

extern "C" {
bool pb_init(const char* markup, const byte* font, size_t length, const byte* icons, const byte* armor) {
    ui = new Interface;
    for (int i = 0; i < 328; ++i)
        std::memcpy(ui->painter.atlas.data() + ((i + 1) * Painter::side + 1) * 4, icons + i * 192 * 4, 192 * 4);
    for (int i = 0; i < 96; ++i)
        std::memcpy(ui->painter.atlas.data() + ((i + 1) * Painter::side + 193) * 4, armor + i * 864 * 4, 864 * 4);
    SetSystemInterface(&ui->clock);
    SetRenderInterface(&ui->painter);
    if (!Initialise()) { delete ui; ui = nullptr; return false; }
    if (!LoadFontFace({font, length}, "Jersey", Style::FontStyle::Normal, Style::FontWeight::Normal)) return false;
    ui->context = CreateContext("battle", {1600, 900});
    if (!ui->context) return false;
    ui->doc = ui->context->LoadDocumentFromMemory(markup);
    if (!ui->doc) return false;
    ui->doc->AddEventListener(EventId::Click, &ui->clicks);
    ui->doc->Show();
    return true;
}

void pb_shutdown() {
    if (!ui) return;
    Shutdown();
    delete ui;
    ui = nullptr;
}

void pb_size(int w, int h) {
    if (ui->size == Vector2i(w, h)) return;
    ui->size = {w, h};
    ui->context->SetDimensions(ui->size);
    ui->context->Update();
}

bool pb_pointer(int x, int y, int button) {
    auto* c = ui->context;
    bool hit = !c->ProcessMouseMove(x, y, 0);
    if (button == 1) c->ProcessMouseButtonDown(0, 0);
    if (button == 2) c->ProcessMouseButtonUp(0, 0);
    return hit;
}

const char* pb_action() {
    static String result;
    result.swap(ui->clicks.action);
    ui->clicks.action.clear();
    return result.c_str();
}

void pb_set(const char* id, const char* markup, const char* classes) {
    if (auto* e = ui->doc->GetElementById(id)) {
        if (markup) e->SetInnerRML(markup);
        if (classes) e->SetClassNames(classes);
    }
}

bool pb_render(float* map) {
    auto& p = ui->painter;
    p.points.clear();
    ui->context->Update();
    ui->context->Render();
    auto* radar = ui->doc->GetElementById("radar");
    if (radar && radar->IsVisible(true)) {
        auto at = radar->GetAbsoluteOffset(BoxArea::Content);
        auto size = radar->GetBox().GetSize(BoxArea::Content);
        map[0] = at.x; map[1] = at.y; map[2] = size.x; map[3] = size.y;
    }
    return !p.overflow;
}

size_t pb_copy(byte* out, size_t capacity) {
    auto& points = ui->painter.points;
    if (points.size() > capacity) return SIZE_MAX;
    if (!points.empty()) std::memcpy(out, points.data(), points.size() * sizeof(Point));
    return points.size();
}

unsigned pb_atlas(unsigned previous, byte* out, size_t capacity) {
    auto& p = ui->painter;
    if (capacity < p.atlas.size()) return 0;
    if (previous != p.revision) std::memcpy(out, p.atlas.data(), p.atlas.size());
    return p.revision;
}
}
