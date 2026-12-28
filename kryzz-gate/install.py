"""Apply after stable/extend.py, optionally after cache.py edit. No remote operations."""
from pathlib import Path
src=Path('.github/workflows/kryzz-proof.yml')
text=src.read_text()
def change(old,new,n=1):
    global text
    if text.count(old)!=n: raise ValueError("Unexpected workflow base "+old)
    text=text.replace(old,new)
change("startsWith(github.event.head_commit.message, 'Kryzz review ')", "startsWith(github.event.head_commit.message, 'Kryzz review ') || startsWith(github.event.head_commit.message, 'Kryzz attest ')")
change('      digest: ${{ steps.review.outputs.digest }}','      attest: ${{ steps.intent.outputs.attest }}\n      digest: ${{ steps.review.outputs.digest }}')
change("""          sparse-checkout: |
            kryzz-ci
            integration
      - id: review""","""          fetch-depth: 2
          sparse-checkout: |
            kryzz-ci
            kryzz-gate
            integration
      - id: intent
        env:
          DISPATCH_MANIFEST: ${{ inputs.manifest_sha256 }}
          TRIGGER_LOGIN: ${{ github.triggering_actor }}
        run: python kryzz-gate/gate.py intent
      - id: review""")
start=text.index('          MANIFEST: ${{ inputs.manifest_sha256 }}')
end=text.index('      - uses: actions/upload-artifact',start)
text=text[:start]+"""          REVIEW: ${{ steps.intent.outputs.manifest }}
        run: python kryzz-ci/prepare.py review
"""+text[end:]
change('vars.KRYZZ_ATTEST','needs.review.outputs.attest',3)
change("    needs: verify\n    runs-on: ubuntu-24.04","    needs: [review, verify]\n    runs-on: ubuntu-24.04")
dest=src.with_name('kryzz-draft.yml')
if dest.exists(): raise ValueError('Draft workflow already exists')
dest.write_bytes(Path(__file__).with_name('draft.yml.in').read_bytes())
src.write_bytes(text.encode())
