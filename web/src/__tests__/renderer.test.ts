// @vitest-environment happy-dom
import { describe, expect, it, vi } from 'vitest';
import { getDefaultEdits } from '../utils/edits';
import {
  transformQuadUV,
  WEBGL_VERTEX_SHADER_SRC,
  WebGLRenderer,
} from '../WebGLRenderer';

interface GlCallSpies {
  uniform1i: ReturnType<typeof vi.fn>;
  uniform1f: ReturnType<typeof vi.fn>;
  uniform2f: ReturnType<typeof vi.fn>;
  shaderSource: ReturnType<typeof vi.fn>;
  gl: WebGL2RenderingContext;
  canvas: HTMLCanvasElement;
}

function createMockWebGL2(): GlCallSpies {
  const uniform1i = vi.fn();
  const uniform1f = vi.fn();
  const uniform2f = vi.fn();
  const shaderSource = vi.fn();

  const glStub = {
    VERTEX_SHADER: 0x8b31,
    FRAGMENT_SHADER: 0x8b30,
    COMPILE_STATUS: 0x8b81,
    LINK_STATUS: 0x8b82,
    UNIFORM_BUFFER: 0x8a11,
    DYNAMIC_DRAW: 0x88e8,
    ARRAY_BUFFER: 0x8892,
    STATIC_DRAW: 0x88e4,
    FLOAT: 0x1406,
    TEXTURE0: 0x84c0,
    TEXTURE2: 0x84c2,
    TEXTURE3: 0x84c3,
    TEXTURE5: 0x84c5,
    TEXTURE_2D: 0x0de1,
    TEXTURE_3D: 0x806f,
    RGBA: 0x1908,
    RGBA16F: 0x881a,
    HALF_FLOAT: 0x140b,
    UNSIGNED_BYTE: 0x1401,
    TEXTURE_WRAP_S: 0x2802,
    TEXTURE_WRAP_T: 0x2803,
    TEXTURE_WRAP_R: 0x8072,
    TEXTURE_MIN_FILTER: 0x2801,
    TEXTURE_MAG_FILTER: 0x2800,
    CLAMP_TO_EDGE: 0x812f,
    LINEAR: 0x2601,
    COLOR_BUFFER_BIT: 0x4000,
    TRIANGLE_STRIP: 0x0005,
    INVALID_INDEX: 0xffffffff,
    UNPACK_FLIP_Y_WEBGL: 0x9240,
    canvas: { width: 1200, height: 800 },
    createShader: vi.fn(() => ({})),
    shaderSource,
    compileShader: vi.fn(),
    getShaderParameter: vi.fn(() => true),
    getShaderInfoLog: vi.fn(() => ''),
    deleteShader: vi.fn(),
    createProgram: vi.fn(() => ({})),
    attachShader: vi.fn(),
    linkProgram: vi.fn(),
    getProgramParameter: vi.fn(() => true),
    getProgramInfoLog: vi.fn(() => ''),
    useProgram: vi.fn(),
    deleteProgram: vi.fn(),
    getUniformBlockIndex: vi.fn(() => 0),
    uniformBlockBinding: vi.fn(),
    createBuffer: vi.fn(() => ({})),
    bindBuffer: vi.fn(),
    bufferData: vi.fn(),
    bufferSubData: vi.fn(),
    bindBufferBase: vi.fn(),
    deleteBuffer: vi.fn(),
    getUniformLocation: vi.fn(
      (_prog: WebGLProgram, name: string) =>
        ({ name }) as unknown as WebGLUniformLocation,
    ),
    uniform1i,
    uniform1f,
    uniform2f,
    createVertexArray: vi.fn(() => ({})),
    bindVertexArray: vi.fn(),
    deleteVertexArray: vi.fn(),
    getAttribLocation: vi.fn(() => 0),
    enableVertexAttribArray: vi.fn(),
    vertexAttribPointer: vi.fn(),
    createTexture: vi.fn(() => ({})),
    activeTexture: vi.fn(),
    bindTexture: vi.fn(),
    pixelStorei: vi.fn(),
    texImage2D: vi.fn(),
    texImage3D: vi.fn(),
    texParameteri: vi.fn(),
    deleteTexture: vi.fn(),
    getExtension: vi.fn(),
    viewport: vi.fn(),
    clearColor: vi.fn(),
    clear: vi.fn(),
    drawArrays: vi.fn(),
  };

  const canvas = {
    width: 1200,
    height: 800,
    getContext: vi.fn(() => glStub),
  } as unknown as HTMLCanvasElement;

  glStub.canvas = canvas;

  return {
    uniform1i,
    uniform1f,
    uniform2f,
    shaderSource,
    gl: glStub as unknown as WebGL2RenderingContext,
    canvas,
  };
}

describe('WebGLRenderer Rotation & Flip Vertex Geometry Parity', () => {
  it('matches macOS MetalRenderer and Android DarkroomGeometry calculateQuadUVs across all rotations and flips', () => {
    const quadCorners = (
      rot: number,
      flipH: boolean = false,
      flipV: boolean = false,
    ) => ({
      tl: transformQuadUV(0, 0, rot, flipH, flipV),
      tr: transformQuadUV(1, 0, rot, flipH, flipV),
      bl: transformQuadUV(0, 1, rot, flipH, flipV),
      br: transformQuadUV(1, 1, rot, flipH, flipV),
    });

    // 0 deg (identity)
    expect(quadCorners(0)).toEqual({
      tl: { u: 0, v: 0 },
      tr: { u: 1, v: 0 },
      bl: { u: 0, v: 1 },
      br: { u: 1, v: 1 },
    });

    // 90 deg CW: TL=(0,1), TR=(0,0), BL=(1,1), BR=(1,0)
    expect(quadCorners(90)).toEqual({
      tl: { u: 0, v: 1 },
      tr: { u: 0, v: 0 },
      bl: { u: 1, v: 1 },
      br: { u: 1, v: 0 },
    });

    // 180 deg: TL=(1,1), TR=(0,1), BL=(1,0), BR=(0,0)
    expect(quadCorners(180)).toEqual({
      tl: { u: 1, v: 1 },
      tr: { u: 0, v: 1 },
      bl: { u: 1, v: 0 },
      br: { u: 0, v: 0 },
    });

    // 270 deg CW (also -90 normalized): TL=(1,0), TR=(1,1), BL=(0,0), BR=(0,1)
    expect(quadCorners(270)).toEqual({
      tl: { u: 1, v: 0 },
      tr: { u: 1, v: 1 },
      bl: { u: 0, v: 0 },
      br: { u: 0, v: 1 },
    });
    expect(quadCorners(-90)).toEqual(quadCorners(270));
    expect(quadCorners(450)).toEqual(quadCorners(90));

    // 90 deg CW + horizontal flip: swaps screen left/right -> TL=(0,0), TR=(0,1), BL=(1,0), BR=(1,1)
    expect(quadCorners(90, true, false)).toEqual({
      tl: { u: 0, v: 0 },
      tr: { u: 0, v: 1 },
      bl: { u: 1, v: 0 },
      br: { u: 1, v: 1 },
    });

    // 90 deg CW + vertical flip: swaps screen top/bottom -> TL=(1,1), TR=(1,0), BL=(0,1), BR=(0,0)
    expect(quadCorners(90, false, true)).toEqual({
      tl: { u: 1, v: 1 },
      tr: { u: 1, v: 0 },
      bl: { u: 0, v: 1 },
      br: { u: 0, v: 0 },
    });
  });

  it('compiles u_rotation into vertex shader and binds normalized rotation on render', () => {
    const mock = createMockWebGL2();
    const renderer = new WebGLRenderer(mock.canvas);
    expect(WEBGL_VERTEX_SHADER_SRC).toContain('uniform int u_rotation;');
    expect(mock.shaderSource).toHaveBeenCalledWith(
      expect.anything(),
      expect.stringContaining('uniform int u_rotation;'),
    );

    const fakeBitmap = {
      width: 4000,
      height: 3000,
    } as unknown as HTMLCanvasElement;
    renderer.uploadImage(fakeBitmap);

    const edits = {
      ...getDefaultEdits(true),
      rotation: 90,
      flip_horizontal: true,
      flip_vertical: false,
    };

    mock.uniform1i.mockClear();
    mock.uniform2f.mockClear();
    renderer.render(edits);

    expect(mock.uniform1i).toHaveBeenCalledWith(
      expect.objectContaining({ name: 'u_rotation' }),
      90,
    );
    expect(mock.uniform2f).toHaveBeenCalledWith(
      expect.objectContaining({ name: 'u_flip' }),
      1.0,
      0.0,
    );

    // Negative rotation wraps cleanly to [0, 360)
    mock.uniform1i.mockClear();
    renderer.render({ ...edits, rotation: -90 });
    expect(mock.uniform1i).toHaveBeenCalledWith(
      expect.objectContaining({ name: 'u_rotation' }),
      270,
    );
  });

  it('bypasses both u_rotation and u_flip when rendering baked intermediate textures', () => {
    const mock = createMockWebGL2();
    const renderer = new WebGLRenderer(mock.canvas);

    const intermediateBitmap = {
      width: 900,
      height: 1200,
    } as unknown as HTMLCanvasElement;
    renderer.uploadIntermediate(intermediateBitmap);

    const edits = {
      ...getDefaultEdits(true),
      rotation: 90,
      flip_horizontal: true,
      flip_vertical: true,
    };

    mock.uniform1i.mockClear();
    mock.uniform2f.mockClear();
    renderer.render(edits);

    expect(mock.uniform1i).toHaveBeenCalledWith(
      expect.objectContaining({ name: 'u_rotation' }),
      0,
    );
    expect(mock.uniform2f).toHaveBeenCalledWith(
      expect.objectContaining({ name: 'u_flip' }),
      0.0,
      0.0,
    );
  });
});
