@echo off
setlocal DisableDelayedExpansion
"%~dp0kryzz-setup.exe" install
exit /b %ERRORLEVEL%
