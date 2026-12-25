$ErrorActionPreference = "Stop"
python -B "$PSScriptRoot/game/deploy/source_assets.py" @args
exit $LASTEXITCODE
