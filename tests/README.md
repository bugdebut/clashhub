# Tests

Put tests near the module or in this directory according to the behavior being tested.

Recommended progression:
1. Unit tests for pure business rules and state transitions.
2. Integration tests for feature flows.
3. GPUI Kit headless UI tests for pointer, keyboard, focus, layout, and accessibility behavior where supported by the selected API/version.

Do not claim a test passed unless it was executed. Keep visual-only changes focused on appropriate manual review rather than brittle pixel-size assertions.
