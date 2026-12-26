@echo off
setlocal EnableExtensions DisableDelayedExpansion
pushd "%~dp0..\.." || exit /b 1
set "CSC_EXE=%SystemRoot%\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
set "SETUP_DIR=windows\installer"
set "PACKAGE=dist\Game-DeVIce-0.5.1-r15.1-continued3-VODKA-LMB.zip"
set "OUTPUT=dist\Game-DeVIce-0.5.1-r15.1-continued3-Setup.exe"

for %%F in (LmbHashes.cs lmb-stock.dll lmb-paging.dll) do (
    if not exist "target\%%F" (
        echo Missing target\%%F. Run windows\installer\vise\prepare.py first. See WINDOWS.md. 1>&2
        goto :fail
    )
)
if not exist "%CSC_EXE%" (
    echo The 64-bit Microsoft .NET Framework C# compiler was not found. 1>&2
    goto :fail
)
if not exist "%PACKAGE%" (
    echo Build the mod package first. Missing "%PACKAGE%". 1>&2
    goto :fail
)
for %%F in (ScreenMesh.cs GameArchive.cs GamePaths.cs LmbCore.cs Installer.cs Program.cs setup.manifest Setup.ico Cover.jpg) do (
    if not exist "%SETUP_DIR%\%%F" (
        echo Missing setup input "%SETUP_DIR%\%%F". 1>&2
        goto :fail
    )
)

"%CSC_EXE%" /nologo /noconfig /langversion:5 /codepage:65001 /target:winexe /platform:x64 ^
    /optimize+ /debug- /warn:4 /main:GameDeviceSetup.Program /out:"%OUTPUT%" ^
    /win32manifest:"%SETUP_DIR%\setup.manifest" /win32icon:"%SETUP_DIR%\Setup.ico" ^
    /reference:System.dll,System.Core.dll,System.Runtime.Serialization.dll,System.Xml.dll,System.IO.Compression.dll,System.Windows.Forms.dll,System.Drawing.dll ^
    /resource:"%SETUP_DIR%\Cover.jpg",Cover.jpg /resource:"%PACKAGE%",Package.zip ^
    /resource:"target\lmb-stock.dll",LmbStock.dll /resource:"target\lmb-paging.dll",LmbPaging.dll ^
    "target\LmbHashes.cs" "%SETUP_DIR%\LmbCore.cs" "%SETUP_DIR%\ScreenMesh.cs" "%SETUP_DIR%\GameArchive.cs" "%SETUP_DIR%\GamePaths.cs" "%SETUP_DIR%\Installer.cs" "%SETUP_DIR%\Program.cs"
if errorlevel 1 goto :fail
python windows\package.py --checksums
if errorlevel 1 goto :fail
echo Built "%OUTPUT%".
popd
exit /b 0

:fail
popd
exit /b 1
