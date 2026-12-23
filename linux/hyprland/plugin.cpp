// SPDX-License-Identifier: GPL-2.0-or-later
#include <hyprland/src/plugins/PluginAPI.hpp>
#include <hyprland/src/Compositor.hpp>
#include <hyprland/src/desktop/view/Window.hpp>
#include <hyprland/src/desktop/Workspace.hpp>
#include <hyprland/src/render/Renderer.hpp>
#include <hyprland/src/render/OpenGL.hpp>
#include <hyprland/src/render/pass/PassElement.hpp>
#include <hyprland/src/helpers/Monitor.hpp>
#include "gpu.hpp"
#include <json-c/json.h>
#include <wayland-server-core.h>
#include <sys/file.h>
#include <sys/socket.h>
#include <sys/un.h>
#include <unistd.h>
#include <map>
#include <cmath>
#include <cstring>

namespace {
constexpr const char *passName = "LumenGlass";
struct Layout {
    double w, h, bend;
    size_t count;
    std::array<std::array<double, 5>, 5> panes;
};

bool parse(const std::string &line, Layout &layout) {
    std::unique_ptr<json_object, decltype(&json_object_put)> doc(json_tokener_parse(line.c_str()), json_object_put);
    if (!doc)
        return false;
    auto get = [&](const char *key) { return json_object_object_get(doc.get(), key); };
    auto number = [](json_object *item) {
        return json_object_is_type(item, json_type_double) || json_object_is_type(item, json_type_int)
                   ? json_object_get_double(item)
                   : NAN;
    };
    Layout l{};
    l.w = number(get("width"));
    l.h = number(get("height"));
    l.bend = number(get("bend"));
    auto list = get("panes");
    if (!(l.w >= 1 && l.w <= 32768 && l.h >= 1 && l.h <= 32768 && l.bend > 0 && l.bend <= 24) ||
        !json_object_is_type(list, json_type_array) || json_object_array_length(list) > 5)
        return false;
    l.count = json_object_array_length(list);
    for (size_t i = 0; i < l.count; i++) {
        auto a = json_object_array_get_idx(list, i);
        if (!json_object_is_type(a, json_type_array) || json_object_array_length(a) != 5)
            return false;
        for (int j = 0; j < 5; j++)
            l.panes[i][j] = number(json_object_array_get_idx(a, j));
        auto [x, y, w, h, r] = l.panes[i];
        if (!(x >= 0 && y >= 0 && w > 0 && h > 0 && x + w <= l.w + 1 && y + h <= l.h + 1 && r > 0 && r <= 100))
            return false;
    }
    layout = l;
    return true;
}

struct Client {
    pid_t pid;
    int fd;
    wl_event_source *source = nullptr;
    PHLWINDOWREF window;
    std::string buffer;
    Layout layout{};
    std::map<int64_t, std::array<Tile, 5>> outputs;
    bool seen = false;
};
Shader shader;
std::map<int, Client> clients;
int server = -1, lockFd = -1;
wl_event_source *listener = nullptr;
std::string path;
SP<HOOK_CALLBACK_FN> renderHook, openHook, closeHook, monitorHook;

void disconnectClient(int fd) {
    auto it = clients.find(fd);
    if (it == clients.end())
        return;
    auto &c = it->second;
    if (c.source)
        wl_event_source_remove(c.source);
    close(fd);
    if (auto w = c.window.lock())
        g_pHyprRenderer->damageWindow(w);
    g_pHyprRenderer->makeEGLCurrent();
    for (auto &[_, tiles] : c.outputs)
        for (auto &t : tiles)
            t.clear();
    clients.erase(it);
}

void matchWindow(Client &c, PHLWINDOW w) {
    if (!w || c.window || !w->m_isMapped || w->getPID() != c.pid ||
        (w->m_class != "io.github.Thunder1650V.LumenPDF" && w->m_class != "LUMEN PDF"))
        return;
    if (send(c.fd, "OK\n", 3, MSG_NOSIGNAL) == 3)
        c.window = w;
}

int readClient(int fd, uint32_t mask, void *) {
    if (mask & (WL_EVENT_HANGUP | WL_EVENT_ERROR)) {
        disconnectClient(fd);
        return 0;
    }
    char data[2048];
    ssize_t size = recv(fd, data, sizeof(data), 0);
    if (size < 0 && (errno == EINTR || errno == EAGAIN))
        return 0;
    auto &c = clients.at(fd);
    auto w = c.window.lock();
    if (size <= 0 || !w) {
        disconnectClient(fd);
        return 0;
    }
    c.buffer.append(data, size);
    auto end = c.buffer.rfind('\n');
    if (end != std::string::npos) {
        auto start = end ? c.buffer.rfind('\n', end - 1) + 1 : 0;
        if (end - start > 2048 || !parse(c.buffer.substr(start, end - start), c.layout)) {
            disconnectClient(fd);
            return 0;
        }
        c.buffer.erase(0, end + 1);
        g_pHyprRenderer->damageWindow(w);
    }
    if (c.buffer.size() > 2048)
        disconnectClient(fd);
    return 0;
}

int acceptClient(int fd, uint32_t, void *) {
    const int s = accept4(fd, nullptr, nullptr, SOCK_NONBLOCK | SOCK_CLOEXEC);
    if (s < 0)
        return 0;
    ucred peer{};
    socklen_t len = sizeof(peer);
    if (getsockopt(s, SOL_SOCKET, SO_PEERCRED, &peer, &len) || peer.uid != getuid() || peer.pid <= 0 ||
        clients.size() >= 8 || std::ranges::any_of(clients, [&](auto &p) { return p.second.pid == peer.pid; })) {
        close(s);
        return 0;
    }
    auto &c = clients[s];
    c.pid = peer.pid;
    c.fd = s;
    c.source = wl_event_loop_add_fd(g_pCompositor->m_wlEventLoop, s, WL_EVENT_READABLE, readClient, nullptr);
    if (!c.source)
        disconnectClient(s);
    else
        for (auto &w : g_pCompositor->m_windows)
            matchWindow(c, w);
    return 0;
}

bool listenLocal() {
    const char *runtime = getenv("XDG_RUNTIME_DIR");
    if (!runtime || *runtime != '/')
        return false;
    path = std::string(runtime) + "/lumen-pdf-hyprland-v1";
    sockaddr_un addr{};
    addr.sun_family = AF_UNIX;
    if (path.size() >= sizeof(addr.sun_path))
        return false;
    std::memcpy(addr.sun_path, path.c_str(), path.size() + 1);
    lockFd = open((path + ".lock").c_str(), O_CREAT | O_RDWR | O_CLOEXEC | O_NOFOLLOW, 0600);
    if (lockFd < 0 || flock(lockFd, LOCK_EX | LOCK_NB))
        return false;
    server = socket(AF_UNIX, SOCK_STREAM | SOCK_NONBLOCK | SOCK_CLOEXEC, 0);
    if (server < 0)
        return false;
    unlink(path.c_str());
    if (bind(server, reinterpret_cast<sockaddr *>(&addr), sizeof(addr)) || listen(server, 8))
        return false;
    listener = wl_event_loop_add_fd(g_pCompositor->m_wlEventLoop, server, WL_EVENT_READABLE, acceptClient, nullptr);
    return listener != nullptr;
}

class LensPass final : public IPassElement {
    int fd;
    CBox box;

  public:
    LensPass(int fd_, CBox box_) : fd(fd_), box(box_) {}
    const char *passName() override { return "LumenGlass"; }
    bool needsLiveBlur() override { return false; }
    bool needsPrecomputeBlur() override { return false; }
    std::optional<CBox> boundingBox() override { return box; }

    void draw(const CRegion &damage) override {
        auto mon = g_pHyprOpenGL->m_renderData.pMonitor.lock();
        auto it = clients.find(fd);
        if (!mon || it == clients.end() || damage.empty())
            return;
        auto &c = it->second;
        auto &l = c.layout;
        auto &tiles = c.outputs[mon->m_id];
        const double sx = box.width / l.w, sy = box.height / l.h, scale = mon->m_scale;
        if (std::min(sx, sy) <= 0 || std::max(sx, sy) > 8)
            return;

        // Same transform used by Hyprland's scissor boxes. All draws are
        // restricted to the device damage supplied to this render pass.
        auto device = [&](CBox b) {
            return b
                .transform(Math::wlTransformToHyprutils(Math::invertTransform(mon->m_transform)), mon->m_transformedSize.x,
                           mon->m_transformedSize.y)
                .round();
        };
        const int mw = mon->m_pixelSize.x, mh = mon->m_pixelSize.y;
        std::optional<GLState> state;
        for (size_t i = 0; i < l.count; i++) {
            auto [px, py, pw, ph, pr] = l.panes[i];
            const auto p =
                device(CBox{(box.x + px * sx) * scale, (box.y + py * sy) * scale, pw * sx * scale, ph * sy * scale});
            const int x = p.x, y = p.y, w = p.width, h = p.height;
            if (w < 2 || h < 2 || int64_t(w) * h > 4194304 || w > 8192 || h > 8192)
                continue;
            const double unit = std::min(sx, sy) * scale;
            float r = std::min({pr * unit, w * .5, h * .5});
            int pad = std::ceil(r) + 2;
            bool bound = false;
            auto strip = [&](int lft, int top, int right, int bottom) {
                damage.forEachRect([&](const pixman_box32_t &area) {
                    auto d =
                        device(CBox{double(area.x1), double(area.y1), double(area.x2 - area.x1), double(area.y2 - area.y1)});
                    int x1 = std::max({lft, int(d.x), 0}), y1 = std::max({top, int(d.y), 0});
                    int x2 = std::min({right, int(d.x + d.width), mw}), y2 = std::min({bottom, int(d.y + d.height), mh});
                    if (x1 >= x2 || y1 >= y2)
                        return;
                    if (!state) {
                        state.emplace();
                        glUseProgram(shader.program);
                        glUniform2f(shader.outputSize, mw, mh);
                    }
                    if (!bound) {
                        tiles[i].bind(w, h);
                        shader.set(x, y, w, h, r, l.bend * unit, tiles[i]);
                        bound = true;
                    }
                    glCopyTexSubImage2D(GL_TEXTURE_2D, 0, x1 - x, y1 - y, x1, y1, x2 - x1, y2 - y1);
                    glScissor(x1, y1, x2 - x1, y2 - y1);
                    glDrawArrays(GL_TRIANGLE_STRIP, 0, 4);
                });
            };
            if (w > 2 * pad && h > 2 * pad) {
                strip(x, y, x + w, y + pad);
                strip(x, y + h - pad, x + w, y + h);
                strip(x, y + pad, x + pad, y + h - pad);
                strip(x + w - pad, y + pad, x + w, y + h - pad);
            } else
                strip(x, y, x + w, y + h);
        }
    }
};

void onRender(void *, SCallbackInfo &, std::any data) {
    if (clients.empty())
        return;
    auto stage = std::any_cast<eRenderStage>(data);
    if (stage == RENDER_BEGIN) {
        for (auto &[_, c] : clients)
            c.seen = false;
        return;
    }
    if (stage != RENDER_PRE_WINDOW)
        return;
    auto w = g_pHyprOpenGL->m_renderData.currentWindow.lock();
    auto mon = g_pHyprOpenGL->m_renderData.pMonitor.lock();
    if (!w || !mon || !w->m_workspace || w->isHidden())
        return;
    for (auto &[fd, c] : clients) {
        // Hyprland emits a second pre-window event for a popup pass.
        if (c.seen || c.window.lock() != w || !c.layout.count)
            continue;
        c.seen = true;
        auto pos = w->m_realPosition->value() - mon->m_position;
        if (!w->m_pinned)
            pos += w->m_workspace->m_renderOffset->value();
        g_pHyprRenderer->m_renderPass.add(makeUnique<LensPass>(fd, CBox{pos, w->m_realSize->value()}));
    }
}

void stop() {
    renderHook.reset();
    openHook.reset();
    closeHook.reset();
    monitorHook.reset();
    if (listener)
        wl_event_source_remove(listener);
    listener = nullptr;
    if (server >= 0) {
        close(server);
        unlink(path.c_str());
        server = -1;
    }
    if (lockFd >= 0)
        close(lockFd);
    lockFd = -1;
    while (!clients.empty())
        disconnectClient(clients.begin()->first);
    if (shader.program) {
        g_pHyprRenderer->makeEGLCurrent();
        glDeleteProgram(shader.program);
        shader.program = 0;
    }
}
} // namespace

APICALL EXPORT std::string PLUGIN_API_VERSION() { return HYPRLAND_API_VERSION; }
APICALL EXPORT PLUGIN_DESCRIPTION_INFO PLUGIN_INIT(HANDLE handle) {
    if (std::string_view(__hyprland_api_get_hash()) != __hyprland_api_get_client_hash())
        throw std::runtime_error("LUMEN Glass needs matching Hyprland headers");
    g_pHyprRenderer->makeEGLCurrent();
    if (!shader.init() || !listenLocal()) {
        stop();
        throw std::runtime_error("Could not start the LUMEN Glass shader or local socket");
    }
    renderHook = HyprlandAPI::registerCallbackDynamic(handle, "render", onRender);
    openHook = HyprlandAPI::registerCallbackDynamic(handle, "openWindow", [](void *, SCallbackInfo &, std::any data) {
        auto w = std::any_cast<PHLWINDOW>(data);
        for (auto &[_, c] : clients)
            matchWindow(c, w);
    });
    closeHook = HyprlandAPI::registerCallbackDynamic(handle, "closeWindow", [](void *, SCallbackInfo &, std::any data) {
        auto w = std::any_cast<PHLWINDOW>(data);
        for (auto &[fd, c] : clients)
            if (c.window.lock() == w) {
                disconnectClient(fd);
                break;
            }
    });
    monitorHook = HyprlandAPI::registerCallbackDynamic(handle, "monitorRemoved", [](void *, SCallbackInfo &, std::any) {
        g_pHyprRenderer->makeEGLCurrent();
        for (auto &[_, c] : clients) {
            for (auto &[id, tiles] : c.outputs)
                for (auto &t : tiles)
                    t.clear();
            c.outputs.clear();
        }
    });
    return {"LUMEN Glass", "Refract the desktop behind LUMEN PDF controls", "Thunder1650V", "0.3.0"};
}
APICALL EXPORT void PLUGIN_EXIT() {
    g_pHyprRenderer->m_renderPass.removeAllOfType(passName);
    stop();
}
