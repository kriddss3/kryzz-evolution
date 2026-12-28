"""Local only. Adds an opt-in stable candidate to the reviewed proof workflow."""
from pathlib import Path
from hashlib import sha256
def exact(path,expected):
    data=Path(path).read_bytes().replace(b'\r\n',b'\n')
    if sha256(data).hexdigest()!=expected:raise ValueError("Base proof changed, review before applying "+path)
    return data.decode()
w='.github/workflows/kryzz-proof.yml'
v='kryzz-ci/verify.ps1'
workflow=exact(w,'5da776d37ba8788818706f2a4e0ea1ada6a51a3bed2488a1609a20b76fd6518d')
verify=exact(v,'8c41b8d4824a52063e81e6ea6854fb74d0aa34cb1b85c1b56743e200cf09ad00')
verify+=r'''
if($env:KRYZZ_ATTEST -eq 'true'){
  Copy-Item "$work/kryzz.exe" "$stage/KryzzLauncher.exe"
  [IO.Compression.ZipFile]::CreateFromDirectory($stage,"$work/Kryzz-windows-x64.zip")
  "stable=$((Get-FileHash Kryzz-windows-x64.zip).Hash)" >> $env:GITHUB_OUTPUT
}
'''
workflow=workflow.replace('    needs: [review, cli, native]','''    needs: [review, cli, native]
    outputs:
      stable: ${{ steps.pair.outputs.stable }}''').replace('        run: ./kryzz-ci/verify.ps1','''        id: pair
        env:
          KRYZZ_ATTEST: ${{ vars.KRYZZ_ATTEST }}
        run: ./kryzz-ci/verify.ps1''')
workflow+="""
      - if: vars.KRYZZ_ATTEST == 'true'
        uses: actions/upload-artifact@ea165f8d65b6e75b540449e92b4886f43607fa02
        with:
          name: stable-input-${{ github.run_attempt }}
          path: Kryzz-windows-x64.zip
          retention-days: 1
          compression-level: 0
          if-no-files-found: error
  provenance:
    if: vars.KRYZZ_ATTEST == 'true'
    needs: verify
    runs-on: ubuntu-24.04
    timeout-minutes: 15
    permissions:
      contents: read
      id-token: write
      attestations: write
    steps:
      - uses: actions/download-artifact@d3f86a106a0bac45b974a628896c90dbdf5c8093
        with:
          name: stable-input-${{ github.run_attempt }}
      - env:
          PAIR: ${{ needs.verify.outputs.stable }}
        run: |
          set -euo pipefail
          [[ "$PAIR" =~ ^[0-9A-F]{64}$ ]]
          echo "$PAIR  Kryzz-windows-x64.zip" | sha256sum -c -
      - uses: actions/attest@1e69f48acb82d1966a394da916b4c1698aa569d6
        id: proof
        with:
          subject-path: Kryzz-windows-x64.zip
          create-storage-record: false
      - env:
          BUNDLE: ${{ steps.proof.outputs.bundle-path }}
        run: cp "$BUNDLE" Kryzz-windows-x64.zip.jsonl
      - uses: actions/upload-artifact@ea165f8d65b6e75b540449e92b4886f43607fa02
        with:
          name: stable-pair-${{ github.run_attempt }}
          path: Kryzz-windows-x64.zip*
          retention-days: 1
          compression-level: 0
          if-no-files-found: error
  stable-test:
    needs: [review, provenance]
    runs-on: windows-2025
    timeout-minutes: 35
    steps:
      - uses: actions/checkout@de0fac2e4500dabe0009e67214ff5f5447ce83dd
        with:
          persist-credentials: false
          sparse-checkout: kryzz-stable
      - uses: actions/download-artifact@d3f86a106a0bac45b974a628896c90dbdf5c8093
        with:
          name: stable-pair-${{ github.run_attempt }}
          path: candidate
      - shell: powershell
        env:
          VERSION: ${{ needs.review.outputs.version }}
        run: ./kryzz-stable/stable-test.ps1
"""
Path(w).write_bytes(workflow.encode())
Path(v).write_bytes(verify.encode())
