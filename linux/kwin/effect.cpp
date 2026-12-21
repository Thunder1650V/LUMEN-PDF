// SPDX-License-Identifier: GPL-2.0-or-later
#include "lens.h"
#include <core/rendertarget.h>
#include <core/renderviewport.h>
#include <effect/effect.h>
#include <effect/effecthandler.h>
#include <effect/effectwindow.h>
#include <opengl/eglcontext.h>
#include <opengl/glframebuffer.h>
#include <opengl/glshader.h>
#include <opengl/glshadermanager.h>
#include <opengl/gltexture.h>
#include <opengl/glvertexbuffer.h>
#include <scene/backgroundeffectitem.h>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QLocalServer>
#include <QLocalSocket>
#include <QLockFile>
#include <QStandardPaths>
#include <QTimer>
#include <map>
#include <sys/socket.h>
#include <unistd.h>

namespace KWin
{
struct Surface {
    std::unique_ptr<GLTexture> texture;
    std::unique_ptr<GLFramebuffer> fbo;

    bool prepare(QSize size, GLenum format)
    {
        if (texture && texture->size() == size && texture->internalFormat() == format)
            return fbo && fbo->valid();
        fbo.reset();
        texture = GLTexture::allocate(format, size);
        if (!texture)
            return false;
        texture->setFilter(GL_LINEAR);
        texture->setWrapMode(GL_CLAMP_TO_EDGE);
        fbo = std::make_unique<GLFramebuffer>(texture.get());
        if (!fbo->valid())
            return false;
        auto gl = EglContext::currentContext();
        gl->pushFramebuffer(fbo.get());
        const GLfloat clear[4] = {};
        glClearBufferfv(GL_COLOR, 0, clear);
        gl->popFramebuffer();
        return true;
    }
};

struct Pane {
    QRectF bounds;
    double radius;
    std::unique_ptr<BackgroundEffectItem> damage;
    std::map<RenderView *, Surface> cache;
};

struct Client {
    QLocalSocket *socket = nullptr;
    std::vector<Pane> panes;
    float bend = 0;
};

class LumenGlass final : public Effect
{
    Q_OBJECT
    QLocalServer server;
    std::unique_ptr<QLockFile> lock;
    std::unique_ptr<GLShader> lens;
    std::map<EffectWindow *, Client> clients;
    RenderView *view = nullptr;

    void remove(EffectWindow *w)
    {
        const auto it = clients.find(w);
        if (it == clients.end())
            return;
        auto socket = it->second.socket;
        socket->disconnect(this);
        effects->makeOpenGLContextCurrent();
        clients.erase(it);
        socket->abort();
        socket->deleteLater();
    }

    bool layout(EffectWindow *w, Client &client, const QByteArray &line)
    {
        const auto doc = QJsonDocument::fromJson(line).object();
        const double width = doc["width"].toDouble();
        const double height = doc["height"].toDouble();
        const double bend = doc["bend"].toDouble();
        const auto list = doc["panes"].toArray();
        if (width < 1 || height < 1 || width > 32768 || height > 32768 ||
            !(bend > 0 && bend <= 24) || list.size() > 5)
            return false;

        const QRectF frame = w->contentsRect();
        const double sx = frame.width() / width, sy = frame.height() / height;
        const double scale = std::min(sx, sy);
        if (scale <= 0 || scale > 8)
            return false;
        effects->makeOpenGLContextCurrent();
        client.bend = float(bend * scale);
        client.panes.resize(list.size());
        double area = 0;
        for (int i = 0; i < list.size(); ++i) {
            const auto a = list.at(i).toArray();
            if (a.size() != 5)
                return false;
            for (const auto n : a)
                if (!n.isDouble() || std::abs(n.toDouble()) > 32768)
                    return false;
            auto &p = client.panes[i];
            p.bounds = QRectF(frame.x() + a[0].toDouble() * sx, frame.y() + a[1].toDouble() * sy,
                              a[2].toDouble() * sx, a[3].toDouble() * sy).intersected(frame);
            p.radius = std::min({a[4].toDouble() * scale, p.bounds.width() / 2, p.bounds.height() / 2});
            area += p.bounds.width() * p.bounds.height();
            if (p.radius <= 0 || p.radius > 512 || area > 8 * 1024 * 1024)
                return false;
            if (!p.damage)
                p.damage = std::make_unique<BackgroundEffectItem>(w->windowItem());
            p.damage->setEffectBoundingRect(p.bounds);
            p.damage->setPixelsToExpandRepaintsBelowOpaqueRegions(qCeil(client.bend) + 2);
        }
        w->addRepaintFull();
        return true;
    }

    void attach(QLocalSocket *socket, pid_t pid)
    {
        for (auto w : effects->stackingOrder()) {
            if (w->pid() != pid || !w->isNormalWindow() || clients.contains(w) ||
                !w->windowClass().toLower().contains("lumen"))
                continue;
            clients[w].socket = socket;
            connect(socket, &QLocalSocket::disconnected, this, [this, w, socket] {
                if (clients.contains(w) && clients.at(w).socket == socket) {
                    remove(w);
                    w->addRepaintFull();
                }
            });
            connect(socket, &QLocalSocket::readyRead, this, [this, w, socket] {
                QByteArray last;
                while (socket->canReadLine())
                    last = socket->readLine();
                if (socket->bytesAvailable() >= 2048 ||
                    (!last.isEmpty() && (!clients.contains(w) || !layout(w, clients.at(w), last))))
                    socket->abort();
            });
            socket->write("OK\n");
            return;
        }
        // A transparent Wayland surface may not have committed its first frame yet.
        if (socket->state() == QLocalSocket::ConnectedState && socket->property("tries").toInt() < 20) {
            socket->setProperty("tries", socket->property("tries").toInt() + 1);
            QTimer::singleShot(80, socket, [this, socket, pid] {attach(socket, pid);});
        } else {
            socket->deleteLater();
        }
    }

    void acceptConnection()
    {
        while (auto socket = server.nextPendingConnection()) {
            struct ucred peer{};
            socklen_t length = sizeof(peer);
            socket->setReadBufferSize(2048);
            if (getsockopt(socket->socketDescriptor(), SOL_SOCKET, SO_PEERCRED, &peer, &length) ||
                peer.uid != getuid() || peer.pid <= 0 || clients.size() >= 8) {
                socket->deleteLater();
                continue;
            }
            attach(socket, peer.pid);
        }
    }

    void refract(const RenderTarget &target, const RenderViewport &vp, const Region &region,
                 EffectWindow *w, Pane &pane, float bend)
    {
        const Rect box = pane.bounds.translated(w->pos()).toAlignedRect();
        const Rect device = vp.mapToDeviceCoordinates(box).rounded();
        // The lens cannot sample farther than one radius inward. Avoid
        // copying and shading the clear interior, including long sidebars.
        Region clip = region & device;
        const int pad = qCeil((pane.radius + 2) * vp.scale());
        if (device.width() > 2 * pad && device.height() > 2 * pad)
            clip -= device.adjusted(pad, pad, -pad, -pad);
        if (clip.isEmpty() || device.isEmpty())
            return;
        Surface &s = pane.cache[view];
        GLenum fmt = target.texture() ? target.texture()->internalFormat() : GL_RGBA8;
        if (!s.prepare(box.size(), fmt))
            return;
        // KWin may redraw only a few tiles. Never copy a stale frame of LUMEN
        // itself from outside the damaged region into the backdrop cache.
        const Region dirty = (vp.mapFromDeviceCoordinatesContained(region) & box)
                                 & vp.mapFromDeviceCoordinatesAligned(clip);
        for (const Rect &r : dirty.rects()) {
            if (!s.fbo->blitFromRenderTarget(target, vp, r, r.translated(-box.topLeft())))
                return;
        }
        const Rect screen = box.scaled(vp.scale()).rounded();
        QMatrix4x4 matrix = vp.projectionMatrix();
        matrix.translate(screen.x(), screen.y());
        std::vector<GLVertex2D> vertices;
        for (const Rect &r : clip.rects()) {
            const auto q = r.translated(-device.topLeft());
            const auto vertex = [&](float x, float y) {
                return GLVertex2D{QVector2D(x, y), QVector2D(x / device.width(), 1.f - y / device.height())};
            };
            auto tl = vertex(q.left(), q.top()), tr = vertex(q.right(), q.top());
            auto bl = vertex(q.left(), q.bottom()), br = vertex(q.right(), q.bottom());
            vertices.insert(vertices.end(), {tl, tr, br, tl, br, bl});
        }
        ShaderBinder bind(lens.get());
        lens->setUniform("modelViewProjectionMatrix", matrix);
        lens->setUniform("extent", QVector2D(box.width(), box.height()));
        lens->setUniform("radius", float(pane.radius));
        lens->setUniform("rimWidth", float(pane.radius * 0.88));
        lens->setUniform("bend", std::min(bend, float(pane.radius * 0.85)));
        auto buffer = GLVertexBuffer::streamingBuffer();
        buffer->reset();
        buffer->setVertices(vertices);
        s.texture->bind();
        buffer->render(GL_TRIANGLES);
        s.texture->unbind();
    }

public:
    LumenGlass()
    {
        if (!effects->makeOpenGLContextCurrent())
            return;
        const QByteArray version = EglContext::currentContext()->isOpenGLES()
            ? "#version 300 es\nprecision highp float;\n" : "#version 140\n";
        lens = ShaderManager::instance()->generateCustomShader(ShaderTrait::MapTexture, {}, version + lensFragment);
        if (!lens || !lens->isValid())
            return;
        const auto runtime = QStandardPaths::writableLocation(QStandardPaths::RuntimeLocation);
        if (runtime.isEmpty())
            return;
        const QString path = runtime + "/lumen-pdf-kwin-v1";
        lock = std::make_unique<QLockFile>(path + ".lock");
        lock->setStaleLockTime(0);
        if (!lock->tryLock())
            return;
        QLocalServer::removeServer(path);
        server.setSocketOptions(QLocalServer::UserAccessOption);
        connect(&server, &QLocalServer::newConnection, this, &LumenGlass::acceptConnection);
        connect(effects, &EffectsHandler::windowDeleted, this, &LumenGlass::remove);
        connect(effects, &EffectsHandler::viewRemoved, this, [this](RenderView *gone) {
            effects->makeOpenGLContextCurrent();
            for (auto &[window, client] : clients)
                for (auto &pane : client.panes)
                    pane.cache.erase(gone);
        });
        if (!server.listen(path))
            qWarning() << "LUMEN Glass unavailable:" << server.errorString();
    }

    ~LumenGlass() override
    {
        server.close();
        effects->makeOpenGLContextCurrent();
        while (!clients.empty())
            remove(clients.begin()->first);
        lens.reset();
    }

    bool isActive() const override { return !clients.empty() && !effects->isScreenLocked(); }
    int requestedEffectChainPosition() const override { return 74; }
    void prePaintScreen(ScreenPrePaintData &data, std::chrono::milliseconds time) override
    {
        view = data.view;
        effects->prePaintScreen(data, time);
    }

    void drawWindow(const RenderTarget &target, const RenderViewport &vp, EffectWindow *w,
                    int mask, const Region &region, WindowPaintData &data) override
    {
        auto it = clients.find(w);
        if (it != clients.end() && !(mask & PAINT_WINDOW_TRANSFORMED) && !effects->activeFullScreenEffect()
            && data.xScale() == 1 && data.yScale() == 1 && !data.xTranslation() && !data.yTranslation()
            && w->opacity() * data.opacity() >= 0.99) {
            for (auto &pane : it->second.panes)
                refract(target, vp, region, w, pane, it->second.bend);
        }
        effects->drawWindow(target, vp, w, mask, region, data);
    }
};

KWIN_EFFECT_FACTORY_SUPPORTED_ENABLED(LumenGlass, "metadata.json",
                                      return effects->isOpenGLCompositing();,
                                      return false;)
}
#include "effect.moc"
