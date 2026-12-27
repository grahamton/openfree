# Downloads the pinned llama.cpp build into engine\ and checks it. Run once after
# cloning. To update the engine, change both values below and rerun every test.
param([string]$To = "$PSScriptRoot/../engine")
$ErrorActionPreference = 'Stop'
$version = 'b13726'
$sha256 = 'a8850b42cdcea9f407c748c1dad116472f9f862d83491ec6a60a15cc4ca5cac5'

$zip = Join-Path ([IO.Path]::GetTempPath()) "openfree-engine-$version.zip"
Invoke-WebRequest "https://github.com/ggml-org/llama.cpp/releases/download/$version/llama-$version-bin-win-vulkan-x64.zip" -OutFile $zip
try {
    if ((Get-FileHash $zip -Algorithm SHA256).Hash -ne $sha256) { throw 'The download does not match its checksum.' }
    Expand-Archive $zip $To -Force
} finally { Remove-Item $zip }
if (-not (Test-Path "$To/llama-server.exe")) { throw "llama-server.exe is not directly inside $To." }
"llama.cpp $version is in $((Resolve-Path $To).Path)"
