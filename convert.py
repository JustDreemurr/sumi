"""Regenerate the embedded GLSL from Magpie revision 455885e. Pass its root as argv[1]."""
from pathlib import Path
import json
import re
import sys

shaders = []
for model in ['Upscale_S', 'Upscale_Denoise_S', 'Restore_S', 'Restore_Soft_S']:
    src = Path(sys.argv[1], 'src/Effects/Anime4K/Anime4K_' + model + '.hlsl').read_text()
    layers = src.split('//!PASS ')[1:]
    assert len(layers) == 4
    for k, layer in enumerate(layers):
        dim = 3 if model.startswith('Restore') and k == 3 else 4
        bias = re.search(r'MF[34] result = \{(.*?)\}', layer)[1]
        matrices = re.findall(r'MulAdd\((.*?), MF(\d)x[34]\((.*?)\), result\);', layer)
        assert len(matrices) == (18 if k else 9)
        body = [f'\nvoid main(){{\n vec{dim} r=vec{dim}({bias});']
        for n, (expr, size, weights) in enumerate(matrices):
            x, y = divmod(n % 9, 3)
            assert ('max(-' in expr) == (n >= 9)
            v = f'textureOffset(src,uv,ivec2({x-1},{y-1}))'
            v = f'max({"-" if n >= 9 else ""}{v},0.0)' if k else v + '.rgb'
            body.append(f' r+=mat{size}x{dim}({weights})*{v};')
        if dim == 3:
            body.append(' color=vec4(clamp(texture(original,uv).rgb+strength*r,0.,1.),1.);\n}\n')
        else:
            body.append(' color=r;\n}\n')
        shaders.append('\n'.join(body))

rust_out = [
    '// Derived from Blinue/Magpie, Anime4K (c) bloc97. See LICENSE and Anime4K-LICENSE.',
    'pub const CNN: [&str; 16] = [',
]
for s in shaders:
    rust_out.append('    r#"' + s + '"#,')
rust_out.append('];')
rust_out.append('')
Path('src-tauri/src/models.rs').write_text('\n'.join(rust_out), encoding='utf-8')

ts_out = [
    '// Derived from Blinue/Magpie, Anime4K (c) bloc97. See LICENSE and Anime4K-LICENSE.',
    'export const ANIME4K_CNN_SHADERS: readonly string[] = ' + json.dumps(shaders, indent=2) + ';',
    '',
]
Path('src/lib/anime4kModels.ts').write_text('\n'.join(ts_out), encoding='utf-8')
