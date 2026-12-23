"""Report model IDs from this thread's turn contexts, never prompt content."""
import json
import os
from pathlib import Path
import re
import sys

thread, count = sys.argv[1:]
home = Path(os.environ.get('CODEX_HOME', Path.home() / '.codex'))
models = []
if re.fullmatch('[a-zA-Z0-9-]+', thread):
    for file in sorted((home / 'sessions').glob('*/*/*/*-' + thread + '.jsonl')):
        with file.open(errors='replace') as stream:
            for line in stream:
                if 'turn_context' not in line:
                    continue
                try:
                    event = json.loads(line)
                    if event['type'] == 'turn_context':
                        model = event['payload']['model']
                        if re.fullmatch(r'[\w./:-]+', model):
                            models.append(model)
                except (KeyError, ValueError, TypeError):
                    continue
if count.isdigit() and len(models) < int(count):
    models.extend(['unknown'] * (int(count) - len(models)))
print('→'.join(models or ['unknown']))
