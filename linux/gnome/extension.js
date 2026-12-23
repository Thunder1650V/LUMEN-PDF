// SPDX-License-Identifier: GPL-2.0-or-later
import Clutter from 'gi://Clutter';
import Cogl from 'gi://Cogl';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import GObject from 'gi://GObject';
import Mtk from 'gi://Mtk';
import Meta from 'gi://Meta';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

const uniforms = 'uniform float glassW, glassH, glassRadius, glassBend, ratioX, ratioY;';
const fragment = `
    vec2 extent = vec2(glassW, glassH);
    vec2 uv = cogl_tex_coord0_in.st;
    vec2 p = (uv - 0.5) * extent;
    vec2 q = max(abs(p) - (extent * 0.5 - glassRadius), vec2(0.0));
    float t = (glassRadius - length(q)) / (glassRadius * 0.88);
    if (t < 0.0 || t >= 1.0) discard;
    vec2 normal = sign(p) * q / max(0.001, length(q));
    float curve = (1.0 - t) * (1.0 - t) * smoothstep(0.0, 0.12, t);
    cogl_color_out = texture2D(cogl_sampler0, (uv - normal * curve * glassBend / extent) * vec2(ratioX, ratioY));
`;

// One reusable offscreen target per pane and stage view. In particular the
// sidebar's large clear centre is never sampled by the fragment shader.
let sharedShader;
function paneCache(fb, w, h, radius, bend, previous) {
    const ctx = fb.get_context();
    // Allocate in steps so a resize drag doesn't rebuild five targets per pixel.
    const tw = Math.ceil(w/64)*64, th = Math.ceil(h/64)*64;
    let {copy, pipeline} = previous ?? {};
    if (previous?.tw !== tw || previous?.th !== th) {
        const texture = Cogl.Texture2D.new_with_size(ctx, tw, th);
        copy = Cogl.Offscreen.new_with_texture(texture);
        copy.allocate();
        pipeline = Cogl.Pipeline.new(ctx);
        pipeline.set_layer_texture(0, texture);
        pipeline.set_layer_wrap_mode(0, Cogl.PipelineWrapMode.CLAMP_TO_EDGE);
        if (!sharedShader) {
            sharedShader = Cogl.Snippet.new(Cogl.SnippetHook.FRAGMENT, uniforms, null);
            sharedShader.set_replace(fragment);
        }
        pipeline.add_snippet(sharedShader);
    }
    for (const [name, value] of Object.entries({glassW:w, glassH:h, glassRadius:radius,
        glassBend:bend, ratioX:w/tw, ratioY:h/th}))
        pipeline.set_uniform_1f(pipeline.get_uniform_location(name), value);
    const rim = Math.ceil(radius + 2);
    const strips = w > 2 * rim && h > 2 * rim ?
        [[0,0,w,rim], [0,h-rim,w,h], [0,rim,rim,h-rim], [w-rim,rim,w,h-rim]] :
        [[0,0,w,h]];
    return {copy, pipeline, strips, tw, th, w, h, radius, bend};
}

const Glass = GObject.registerClass(class LumenDesktopLens extends Clutter.Effect {
    setLayout(layout) {
        this.layout = layout;
        this.cache ??= new WeakMap();
        this.get_actor()?.queue_redraw();
    }

    vfunc_paint_node(node, context, flags) {
        try {
            if (this.layout && !Main.overview.visible && !Main.sessionMode.isLocked)
                this.drawPanes(node, context);
        } catch (e) {
            this.layout = null;
            console.error('LUMEN Glass failed', e);
            GLib.idle_add(GLib.PRIORITY_DEFAULT_IDLE, () => {
                this.failed?.();
                return GLib.SOURCE_REMOVE;
            });
        }
        super.vfunc_paint_node(node, context, flags);
    }

    drawPanes(node, context) {
        const actor = this.get_actor();
        if (actor.get_paint_opacity() !== 255 || actor.scale_x !== 1 || actor.scale_y !== 1)
            return;
        const fb = context.get_framebuffer();
        const views = actor.peek_stage_views();
        // Full-output paint passes can use a separate target. Do not reuse a
        // view for window thumbnails, scaled mirrors or ambiguous outputs.
        const view = views.find(v => v.get_framebuffer() === fb) ??
            (views.length === 1 && views[0].get_framebuffer().get_width() === fb.get_width() &&
             views[0].get_framebuffer().get_height() === fb.get_height() ? views[0] : null);
        if (!view)
            return;
        const origin = view.layout;
        const scale = view.get_scale();
        const [ax, ay] = actor.get_transformed_position();
        const frame = actor.meta_window.get_frame_rect();
        const {width, height, panes, bend} = this.layout;
        const sx = frame.width / width, sy = frame.height / height;
        if (Math.min(sx,sy) <= 0 || Math.max(sx,sy) > 8)
            return;
        let slots = this.cache.get(view);
        if (!slots) {
            slots = [];
            this.cache.set(view, slots);
        }
        slots.length = panes.length;
        const clip = context.get_redraw_clip();
        // Copy only pixels repainted below this window. Reading the rest of
        // the framebuffer could feed last frame's toolbar back into itself.
        const dirty = [];
        const collect = (x1, y1, x2, y2) => {
            if (x1 >= x2 || y1 >= y2 || dirty.length >= 96)
                return;
            if (clip) {
                const x = Math.floor(origin.x + x1/scale);
                const y = Math.floor(origin.y + y1/scale);
                const status = clip.contains_rectangle(new Mtk.Rectangle({
                    x, y, width:Math.ceil(origin.x + x2/scale)-x,
                    height:Math.ceil(origin.y + y2/scale)-y}));
                if (status === Mtk.RegionOverlap.OUT)
                    return;
                if (status === Mtk.RegionOverlap.PART) {
                    if (x2-x1 <= 1 && y2-y1 <= 1)
                        return;
                    if (x2-x1 >= y2-y1) {
                        const mid = (x1+x2) >> 1;
                        collect(x1,y1,mid,y2);
                        collect(mid,y1,x2,y2);
                    } else {
                        const mid = (y1+y2) >> 1;
                        collect(x1,y1,x2,mid);
                        collect(x1,mid,x2,y2);
                    }
                    return;
                }
            }
            dirty.push([x1,y1,x2,y2]);
        };
        for (let i=0; i<panes.length; i++) {
            const [px, py, pw, ph, pr] = panes[i];
            const x = Math.round((frame.x + px*sx - origin.x)*scale);
            const y = Math.round((frame.y + py*sy - origin.y)*scale);
            const w = Math.round(pw*sx*scale), h = Math.round(ph*sy*scale);
            if (w < 2 || h < 2 || x >= fb.get_width() || y >= fb.get_height() ||
                x+w <= 0 || y+h <= 0 || w*h > 4194304)
                continue;
            const unit = Math.min(sx,sy)*scale;
            const radius = Math.min(pr*unit, w/2, h/2);
            const strength = Math.min(bend*unit, radius*0.85);
            let c = slots[i];
            if (!c || c.w !== w || c.h !== h || c.radius !== radius || c.bend !== strength)
                slots[i] = c = paneCache(fb, w, h, radius, strength, c);
            let lens = null;
            for (const [l,t,r,b] of c.strips) {
                dirty.length = 0;
                collect(Math.max(x+l,0),Math.max(y+t,0),Math.min(x+r,fb.get_width()),Math.min(y+b,fb.get_height()));
                for (const [x1,y1,x2,y2] of dirty) {
                    fb.blit(c.copy, x1, y1, x1-x, y1-y, x2-x1, y2-y1);
                    if (!lens) {
                        lens = Clutter.PipelineNode.new(c.pipeline);
                        node.add_child(lens);
                    }
                    lens.add_texture_rectangle(new Clutter.ActorBox({
                        x1: origin.x+x1/scale-ax, y1: origin.y+y1/scale-ay,
                        x2: origin.x+x2/scale-ax, y2: origin.y+y2/scale-ay}),
                    (x1-x)/w, (y1-y)/h, (x2-x)/w, (y2-y)/h);
                }
            }
        }
    }
});

function valid({width:w,height:h,bend,panes}) {
    return [w,h,bend].every(Number.isFinite) && w>=1 && w<=32768 && h>=1 && h<=32768 &&
        bend>0 && bend<=24 && Array.isArray(panes) && panes.length<=5 &&
        panes.every(a => Array.isArray(a) && a.length===5 && a.every(Number.isFinite) &&
            a[0]>=0 && a[1]>=0 && a[2]>0 && a[3]>0 && a[4]>0 && a[4]<=100 &&
            a[0]+a[2]<=w+1 && a[1]+a[3]<=h+1);
}

export default class LumenExtension extends Extension {
    enable() {
        this.clients = new Set();
        this.socketPath = GLib.build_filenamev([GLib.get_user_runtime_dir(), 'lumen-pdf-gnome-v1']);
        this.service = new Gio.SocketService();
        this.service.connect('incoming', (_service, connection) => {
            try {
                const pid = connection.get_socket().get_credentials().get_unix_pid();
                if (this.clients.size < 8 && pid > 0)
                    this.accept(connection, pid);
                else
                    connection.close(null);
            } catch {
                connection.close(null);
            }
            return true;
        });
        const addr = Gio.UnixSocketAddress.new(this.socketPath);
        if (GLib.file_test(this.socketPath, GLib.FileTest.EXISTS)) {
            const probe = new Gio.SocketClient();
            try {
                probe.connect(addr, null).close(null);
                return;
            } catch (e) {
                if (!e.matches(Gio.IOErrorEnum, Gio.IOErrorEnum.CONNECTION_REFUSED))
                    throw e;
                GLib.unlink(this.socketPath);
            }
        }
        this.service.add_address(addr, Gio.SocketType.STREAM, Gio.SocketProtocol.DEFAULT, null);
        this.listening = true;
        this.service.start();
    }

    accept(connection, pid) {
        const client = {connection, buffer:'', cancel:new Gio.Cancellable()};
        this.clients.add(client);
        const close = () => this.close(client);
        const attach = () => {
            const actor = global.get_window_actors().find(a => {
                const w = a.meta_window;
                return w?.get_pid() === pid && w.get_window_type() === Meta.WindowType.NORMAL &&
                    w.get_wm_class()?.toLowerCase().includes('lumen') &&
                    !a.get_effect('lumen-desktop-glass');
            });
            if (!actor)
                return;
            this.stopWaiting(client);
            client.actor = actor;
            client.effect = new Glass();
            client.effect.failed = close;
            actor.add_effect_with_name('lumen-desktop-glass', client.effect);
            client.destroy = actor.connect('destroy', () => {
                client.actor = null;
                close();
            });
            connection.get_output_stream().write_all(new TextEncoder().encode('OK\n'), null);
            this.read(client);
        };
        client.map = global.window_manager.connect('map', attach);
        client.timeout = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 2400, () => {
            client.timeout = 0;
            close();
            return GLib.SOURCE_REMOVE;
        });
        attach();
    }

    stopWaiting(c) {
        if (c.map) global.window_manager.disconnect(c.map);
        if (c.timeout) GLib.Source.remove(c.timeout);
        c.map = c.timeout = 0;
    }

    read(c) {
        c.connection.get_input_stream().read_bytes_async(2048, GLib.PRIORITY_DEFAULT, c.cancel, (stream,res) => {
            try {
                const data = stream.read_bytes_finish(res);
                if (!data.get_size() || !this.clients.has(c))
                    return this.close(c);
                c.buffer += new TextDecoder().decode(data.get_data());
                const lines = c.buffer.split('\n');
                c.buffer = lines.pop();
                if (c.buffer.length > 2048)
                    return this.close(c);
                if (lines.length) {
                    const layout = JSON.parse(lines.pop());
                    if (!valid(layout))
                        return this.close(c);
                    c.effect.setLayout(layout);
                }
                this.read(c);
            } catch {
                this.close(c);
            }
        });
    }

    close(c) {
        if (!this.clients.delete(c))
            return;
        this.stopWaiting(c);
        c.cancel.cancel();
        if (c.actor) {
            c.actor.disconnect(c.destroy);
            c.effect.failed = null;
            c.actor.remove_effect(c.effect);
            c.actor.queue_redraw();
        }
        c.connection.close(null);
    }

    disable() {
        this.service.stop();
        this.service.close();
        for (const c of this.clients)
            this.close(c);
        if (this.listening) GLib.unlink(this.socketPath);
        this.listening = false;
        this.service = null;
        sharedShader = null;
    }
}
