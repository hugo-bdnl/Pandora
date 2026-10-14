@echo off
rem Point d'entree des commandes de la variante cpp (spec 3.3). Charge vcvars64.bat, VCPKG_ROOT, VULKAN_SDK.
rem   x.cmd workflow dev | release | asan | lint     -> cmake --workflow --preset <p>
rem   x.cmd <toute autre commande>                   -> executee dans l'environnement MSVC charge
setlocal
set "VS_ROOT=C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools"
if not defined VCPKG_ROOT set "VCPKG_ROOT=%VS_ROOT%\VC\vcpkg"
if not defined VULKAN_SDK set "VULKAN_SDK=C:\VulkanSDK\1.4.363.0"
if not defined PANDORA_AGENT set "PANDORA_AGENT=local"
if not defined PANDORA_BUILD_ROOT set "PANDORA_BUILD_ROOT=D:/pandora-build"
set "VCPKG_DISABLE_METRICS=1"
rem UTF-8 : sans cela, le prefixe localise de /showIncludes (cl en francais) n'est pas reconnu par Ninja.
chcp 65001 >nul
if not defined VSCMD_ARG_TGT_ARCH call "%VS_ROOT%\VC\Auxiliary\Build\vcvars64.bat" >nul
if errorlevel 1 exit /b 1
set "PATH=%VS_ROOT%\VC\Tools\Llvm\x64\bin;%VULKAN_SDK%\Bin;%PATH%"
cd /d "%~dp0"
if "%~1"=="" goto usage
if /i "%~1"=="workflow" goto workflow
%*
exit /b %ERRORLEVEL%

:workflow
cmake --workflow --preset %2
exit /b %ERRORLEVEL%

:usage
echo usage: x.cmd workflow ^<dev^|release^|asan^|lint^> ^| x.cmd ^<commande^>
exit /b 2
