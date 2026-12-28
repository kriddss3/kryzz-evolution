@echo off
setlocal DisableDelayedExpansion
"%~dp0kryzz-rust-setup.exe" install
exit /b %ERRORLEVEL%
