"""Build the two optional, offline LMB resources in an x64 MSVC developer prompt."""
import argparse
from hashlib import sha256
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
from zipfile import ZipFile

HERE = Path(__file__).resolve().parent
TARGET = HERE.parents[2] / 'target'
# Ignore the GitHub ZIP wrapper, timestamps and directory prefix.
VISE_TREE = '0b0d063cc526a82c077b79fbcb43d8d2c767147dd330b19c34cc559f2860959d'
IMGUI = '549963a124817c03514ceb9d3f49d4a5a4c10bdc747fdc62d3797b9b2030135f'
TESTS = (r'dx12_imgui_overlay|^vise.offline.core.(game_ui|registration|dispatch|lifecycle|'
         r'shutdown|deferred_stop|diagnostics|ui_overlay|natives_abi|events_abi|sdk_14|'
         r'callback_drain|pause_menu_abi|log_read_abi)$')


def unpack_vise(archive, folder):
    digest = sha256()
    with ZipFile(archive) as z:
        paths = sorted(p for p in z.namelist() if not p.endswith('/'))
        for name in paths:
            path = name.split('/', 1)[1]
            digest.update(path.encode() + b'\0' + sha256(z.read(name)).digest())
        if digest.hexdigest() != VISE_TREE:
            raise ValueError('Use the original letilav0/VISE v0.9.9 source ZIP.')
        for name in paths:
            dest = folder / name.split('/', 1)[1]
            dest.parent.mkdir(exist_ok=True, parents=True)
            dest.write_bytes(z.read(name))


def build(work, variant, archive, sdl):
    tree = work / variant / 'VISE-0.9.9'
    build_dir = tree.parent / 'build'
    unpack_vise(archive, tree)
    subprocess.run(['git', 'apply', '--whitespace=nowarn', str(HERE / (variant + '.patch'))],
                   cwd=tree, env=dict(os.environ, GIT_CEILING_DIRECTORIES=str(work)), check=True)
    if 'tick_capacity = 32;' not in (tree / 'core/include/vise/offline_core.hpp').read_text('utf-8'):
        raise ValueError('Missing 32-slot patch.')
    subprocess.run([
        'cmake', '-G', 'Ninja', '-S', tree, '-B', build_dir, '-DCMAKE_BUILD_TYPE=Release',
        '-DCMAKE_MSVC_RUNTIME_LIBRARY=MultiThreaded', '-DVISE_BUILD_CORE=ON', '-DVISE_BUILD_HOSTS=ON',
        '-DVISE_BUILD_ADAPTERS=ON', '-DVISE_ENABLE_IMGUI_OVERLAY=ON', '-DVISE_BUILD_PLUGINS=ON',
        '-DVISE_BUILD_MENU_PLUGIN=OFF', '-DBUILD_TESTING=ON', '-DCMAKE_COMPILE_WARNING_AS_ERROR=ON',
        '-DFETCHCONTENT_FULLY_DISCONNECTED=ON',
        '-DFETCHCONTENT_SOURCE_DIR_VISE_IMGUI=' + str(work / 'imgui-1.91.6'),
    ], check=True)
    subprocess.run(['cmake', '--build', build_dir, '--parallel', '10', '--target', 'vise_core_dll',
                    'vise_dx12_imgui_overlay_tests', 'vise_offline_core_tests', 'vise_game_ui_tests'], check=True)
    subprocess.run(['ctest', '--test-dir', build_dir, '-C', 'Release', '-R', TESTS,
                    '--no-tests=error', '--output-on-failure'], check=True)
    if variant == 'paging' and sdl:
        subprocess.run(['cl', '/nologo', '/std:c++20', '/EHsc', '/O2', '/MT', '/W4', '/WX',
                        '/I.', HERE / 'phone_steam_test.cpp'], cwd=tree.parent, check=True)
        subprocess.run([tree.parent / 'phone_steam_test.exe', sdl.resolve()], cwd=tree.parent, check=True)
    return build_dir / 'core' / 'vise_core.dll'


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('vise', type=Path)
    parser.add_argument('imgui', type=Path)
    parser.add_argument('--sdl', type=Path, help='Optional installed SDL3.dll for the controller test')
    args = parser.parse_args()
    TARGET.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=TARGET, prefix='vi-') as tmp:
        work = Path(tmp)
        if sha256(args.imgui.read_bytes()).hexdigest() != IMGUI:
            raise ValueError('Use the original ocornut/imgui v1.91.6 ZIP.')
        with ZipFile(args.imgui) as z:
            z.extractall(work)
        builds = {v: build(work, v, args.vise, args.sdl) for v in ('stock', 'paging')}
        lines = ['namespace GameDeviceSetup { internal static class LmbHashes {']
        for variant, dll in builds.items():
            digest = sha256(dll.read_bytes()).hexdigest().upper()
            print(variant, digest)
            lines.append(f'    internal const string {variant.title()} = "{digest}";')
            shutil.copyfile(dll, TARGET / ('lmb-' + variant + '.dll'))
        (TARGET / 'LmbHashes.cs').write_text('\n'.join(lines + ['} }', '']), encoding='ascii')


if __name__ == '__main__':
    main()
