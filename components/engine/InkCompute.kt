package com.extemporecreare.app.components.engine

import android.opengl.EGL14 as EGL
import android.opengl.GLES31 as GL
import android.util.Log
import java.nio.ByteBuffer
import java.nio.ByteOrder

/** One private ES context, bound only during a synchronous batch on the calling ink worker. */
internal object InkCompute {
    private var display = EGL.EGL_NO_DISPLAY
    private var context = EGL.EGL_NO_CONTEXT
    private var surface = EGL.EGL_NO_SURFACE
    private var program = 0
    private var buffer = 0
    private var scratch: ByteBuffer? = null

    @Synchronized
    fun transfer(rows: FloatArray): Boolean {
        if (EGL.eglGetCurrentContext() != EGL.EGL_NO_CONTEXT) return false
        return try {
            if (context == EGL.EGL_NO_CONTEXT) open()
            check(EGL.eglMakeCurrent(display, surface, surface, context))
            try {
                if (program == 0) prepare()
                dispatch(rows)
            } finally {
                check(EGL.eglMakeCurrent(display, EGL.EGL_NO_SURFACE, EGL.EGL_NO_SURFACE, EGL.EGL_NO_CONTEXT))
            }
            true
        } catch (failure: RuntimeException) {
            Log.w("InkCompute", "GPU transfer failed, using CPU", failure)
            release()
            false
        }
    }

    private fun open() {
        display = EGL.eglGetDisplay(EGL.EGL_DEFAULT_DISPLAY)
        check(display != EGL.EGL_NO_DISPLAY && EGL.eglInitialize(display, null, 0, null, 0))
        val attributes = intArrayOf(
            EGL.EGL_RENDERABLE_TYPE, 0x40, // EGL_OPENGL_ES3_BIT
            EGL.EGL_SURFACE_TYPE, EGL.EGL_PBUFFER_BIT, EGL.EGL_NONE,
        )
        val configs = arrayOfNulls<android.opengl.EGLConfig>(1)
        check(EGL.eglChooseConfig(display, attributes, 0, configs, 0, 1, IntArray(1), 0))
        val config = checkNotNull(configs[0])
        val size = intArrayOf(EGL.EGL_WIDTH, 1, EGL.EGL_HEIGHT, 1, EGL.EGL_NONE)
        surface = EGL.eglCreatePbufferSurface(display, config, size, 0)
        check(surface != EGL.EGL_NO_SURFACE)
        val version = intArrayOf(EGL.EGL_CONTEXT_CLIENT_VERSION, 3, EGL.EGL_NONE)
        context = EGL.eglCreateContext(display, config, EGL.EGL_NO_CONTEXT, version, 0)
        check(context != EGL.EGL_NO_CONTEXT)
    }

    private fun prepare() {
        val shader = GL.glCreateShader(GL.GL_COMPUTE_SHADER)
        check(shader != 0)
        GL.glShaderSource(shader, SOURCE)
        GL.glCompileShader(shader)
        val status = IntArray(1)
        GL.glGetShaderiv(shader, GL.GL_COMPILE_STATUS, status, 0)
        check(status[0] != 0) { GL.glGetShaderInfoLog(shader) }
        program = GL.glCreateProgram()
        GL.glAttachShader(program, shader)
        GL.glLinkProgram(program)
        GL.glDeleteShader(shader)
        GL.glGetProgramiv(program, GL.GL_LINK_STATUS, status, 0)
        check(status[0] != 0) { GL.glGetProgramInfoLog(program) }
        GL.glUseProgram(program)
        GL.glGenBuffers(1, status, 0)
        buffer = status[0]
        check(buffer != 0 && GL.glGetError() == GL.GL_NO_ERROR)
        Log.i("InkCompute", "Wet ink transport on ${GL.glGetString(GL.GL_RENDERER)}")
    }

    private fun dispatch(rows: FloatArray) {
        val bytes = rows.size * Float.SIZE_BYTES
        val data = scratch?.takeIf { it.capacity() >= bytes }
            ?: ByteBuffer.allocateDirect(bytes).order(ByteOrder.nativeOrder()).also { scratch = it }
        data.clear()
        data.asFloatBuffer().put(rows)
        val target = GL.GL_SHADER_STORAGE_BUFFER
        GL.glBindBuffer(target, buffer)
        GL.glBufferData(target, bytes, data, GL.GL_DYNAMIC_COPY)
        GL.glBindBufferBase(target, 0, buffer)
        check(GL.glGetError() == GL.GL_NO_ERROR)
        GL.glDispatchCompute((rows.size / 24 + 63) / 64, 1, 1)
        GL.glMemoryBarrier(GL.GL_BUFFER_UPDATE_BARRIER_BIT)
        check(GL.glGetError() == GL.GL_NO_ERROR)
        val mapped = GL.glMapBufferRange(target, 0, bytes, GL.GL_MAP_READ_BIT) as? ByteBuffer
            ?: error("Ink buffer unavailable")
        try {
            mapped.order(ByteOrder.nativeOrder()).asFloatBuffer().get(rows)
        } finally {
            check(GL.glUnmapBuffer(target) && GL.glGetError() == GL.GL_NO_ERROR)
        }
    }

    @Synchronized
    fun release() {
        if (display != EGL.EGL_NO_DISPLAY) {
            if (context != EGL.EGL_NO_CONTEXT) EGL.eglDestroyContext(display, context)
            if (surface != EGL.EGL_NO_SURFACE) EGL.eglDestroySurface(display, surface)
            EGL.eglTerminate(display)
        }
        display = EGL.EGL_NO_DISPLAY
        context = EGL.EGL_NO_CONTEXT
        surface = EGL.EGL_NO_SURFACE
        program = 0
        buffer = 0
        scratch = null
    }

    // Mirrors Sender::sends. Each invocation owns one directed face. No unordered additions.
    private const val SOURCE = """#version 310 es
precision highp float;
layout(local_size_x=64) in;
layout(std430,binding=0) buffer Faces { vec4 v[]; };
void main() {
    uint i = gl_GlobalInvocationID.x * 6u;
    if (i >= uint(v.length())) return;
    vec4 a=v[i], b=v[i+1u], bed=v[i+2u], f=v[i+3u], s=v[i+4u];
    float push=(b.w<2.0 ? a.z : a.w)*((b.w==0.0 || b.w==2.0) ? -1.0 : 1.0);
    float diff=max(0.0,a.x-max(b.x,f.w*bed.y));
    if (diff==0.0 && push<=0.0) {
        v[i+5u]=vec4(-1.0);
        return;
    }
    float speed=abs(a.z)+abs(a.w), frac=min(speed/a.x,0.55);
    float op=0.09*(f.x*0.75+0.55)*(bed.x+bed.z)*0.5*bed.w*f.z;
    if (b.x<0.06) op*=min(1.0,s.x*(0.015+0.14*clamp((f.x-0.57)*5.0,0.0,1.0)));
    op*=f.y;
    float adv=push>0.0 ? frac*push/speed : 0.0;
    float seep=min(op,0.17-frac*0.25)*diff;
    float dv=seep+adv*a.x;
    float dc=(seep*s.y+adv*a.x)*a.y/a.x;
    if (diff>0.0 && b.x>0.02) dc+=s.z*b.x*max(0.0,a.y/a.x-b.y/b.x);
    float film=clamp((b.z+b.y)*2.5*bed.w,0.0,1.0);
    dc*=1.0-s.w*(1.0-film*film*(3.0-2.0*film));
    v[i+5u]=vec4(dv,dc,a.zw*(dv/a.x));
}
"""
}

// GLOSSARY
// - InkCompute.transfer: synchronous boundary batch. open, prepare, dispatch, release: private EGL and compute resources.
// - SOURCE: six vec4s per face, with the final vector reserved for the result.
