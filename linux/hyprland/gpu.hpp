// SPDX-License-Identifier: GPL-2.0-or-later
#pragma once
#include <GLES3/gl32.h>
#include "../kwin/lens.h"
#include <algorithm>
#include <array>
#include <string>

// Hyprland draws using output-local device coordinates. Generate a quad from
// gl_VertexID, leaving the compositor's vertex arrays and buffers untouched.
constexpr char vertexSource[] = R"(#version 300 es
precision highp float;
uniform vec4 pane;
uniform vec2 outputSize;
out vec2 texcoord0;
void main() {
    texcoord0 = vec2(float(gl_VertexID & 1), float(gl_VertexID >> 1));
    vec2 pixel = pane.xy + texcoord0 * pane.zw;
    gl_Position = vec4(2.0 * pixel / outputSize - 1.0, 0.0, 1.0);
})";

struct GLState {
    GLint program, texture, unit, read, draw, rect[4];
    GLboolean scissor, blend;
    GLState() {
        glGetIntegerv(GL_CURRENT_PROGRAM, &program);
        glGetIntegerv(GL_ACTIVE_TEXTURE, &unit);
        glActiveTexture(GL_TEXTURE0);
        glGetIntegerv(GL_TEXTURE_BINDING_2D, &texture);
        glGetIntegerv(GL_READ_FRAMEBUFFER_BINDING, &read);
        glGetIntegerv(GL_DRAW_FRAMEBUFFER_BINDING, &draw);
        glGetIntegerv(GL_SCISSOR_BOX, rect);
        scissor = glIsEnabled(GL_SCISSOR_TEST);
        blend = glIsEnabled(GL_BLEND);
        glBindFramebuffer(GL_READ_FRAMEBUFFER, draw);
        glDisable(GL_BLEND);
        glEnable(GL_SCISSOR_TEST);
    }
    ~GLState() {
        glBindFramebuffer(GL_READ_FRAMEBUFFER, read);
        glBindTexture(GL_TEXTURE_2D, texture);
        glActiveTexture(unit);
        glUseProgram(program);
        glScissor(rect[0], rect[1], rect[2], rect[3]);
        if (!scissor)
            glDisable(GL_SCISSOR_TEST);
        if (blend)
            glEnable(GL_BLEND);
    }
};

struct Tile {
    GLuint texture = 0;
    int w = 0, h = 0;
    void bind(int width, int height) {
        width = (width + 63) / 64 * 64;
        height = (height + 63) / 64 * 64;
        if (!texture) {
            glGenTextures(1, &texture);
            glBindTexture(GL_TEXTURE_2D, texture);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
        } else
            glBindTexture(GL_TEXTURE_2D, texture);
        if (w != width || h != height) {
            w = width;
            h = height;
            glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA8, w, h, 0, GL_RGBA, GL_UNSIGNED_BYTE, nullptr);
        }
    }
    void clear() {
        if (texture)
            glDeleteTextures(1, &texture);
        *this = {};
    }
};

struct Shader {
    GLuint program = 0;
    GLint pane, outputSize, radius, bend, extent, rimWidth, sampleRatio;

    bool init() {
        auto compile = [](GLenum type, const char *source) {
            GLuint s = glCreateShader(type);
            glShaderSource(s, 1, &source, nullptr);
            glCompileShader(s);
            return s;
        };
        const auto fragment = std::string("#version 300 es\nprecision highp float;\n#define LUMEN_PADDED\n") + lensFragment;
        GLuint vs = compile(GL_VERTEX_SHADER, vertexSource);
        GLuint fs = compile(GL_FRAGMENT_SHADER, fragment.c_str());
        program = glCreateProgram();
        glAttachShader(program, vs);
        glAttachShader(program, fs);
        glLinkProgram(program);
        glDeleteShader(vs);
        glDeleteShader(fs);
        GLint ok = 0;
        glGetProgramiv(program, GL_LINK_STATUS, &ok);
        if (!ok) {
            glDeleteProgram(program);
            program = 0;
            return false;
        }
        sampleRatio = glGetUniformLocation(program, "sampleRatio");
        pane = glGetUniformLocation(program, "pane");
        extent = glGetUniformLocation(program, "extent");
        radius = glGetUniformLocation(program, "radius");
        bend = glGetUniformLocation(program, "bend");
        outputSize = glGetUniformLocation(program, "outputSize");
        rimWidth = glGetUniformLocation(program, "rimWidth");
        return true;
    }
    void set(int x, int y, int w, int h, float r, float strength, const Tile &tile) const {
        glUniform2f(sampleRatio, float(w) / tile.w, float(h) / tile.h);
        glUniform4f(pane, x, y, w, h);
        glUniform2f(extent, w, h);
        glUniform1f(radius, r);
        glUniform1f(bend, std::min(strength, r * .85f));
        glUniform1f(rimWidth, r * .88f);
    }
};
