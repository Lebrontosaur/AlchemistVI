@echo off
rem Double-click: XeSS Quality with larp's frame and GPU profiler on, to find which
rem GPU passes take the time. A little slower than a normal run; play 5-10 minutes.
call "%~dp0run-a750-seeo.cmd" --scale quality --profile %*
