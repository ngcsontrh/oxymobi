#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

GENERATOR="${CLANGSHARP_GENERATOR:-$(command -v ClangSharpPInvokeGenerator || echo "$HOME/.dotnet/tools/ClangSharpPInvokeGenerator")}"
RES_DIR="${CLANG_RESOURCE_DIR:-$(clang -print-resource-dir)}"

rm -rf OxyMobi.Native/Generated

# ClangSharp emits non-zero exit code on benign clang 'Visibility' attribute warnings.
set +e
"$GENERATOR" @generate.rsp --resource-directory "$RES_DIR"
STATUS=$?
set -e

if [[ ! -f OxyMobi.Native/Generated/NativeMethods.cs ]]; then
    echo "ClangSharpPInvokeGenerator failed (exit $STATUS) and did not emit NativeMethods.cs" >&2
    exit 1
fi

# Upgrade DllImport declarations to .NET source-generated [LibraryImport] with Cdecl UnmanagedCallConv.
python3 - <<'PY'
from pathlib import Path
import re

path = Path("OxyMobi.Native/Generated/NativeMethods.cs")
text = path.read_text(encoding="utf-8")

# Ensure System.Runtime.CompilerServices is imported for CallConvCdecl
if "using System.Runtime.CompilerServices;" not in text:
    text = text.replace(
        "using System.Runtime.InteropServices;\n",
        "using System.Runtime.CompilerServices;\nusing System.Runtime.InteropServices;\n",
        1,
    )

# Replace [DllImport("mobi", CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
# with [LibraryImport("mobi")] + [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
text = text.replace(
    '    [DllImport("mobi", CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]\n',
    '    [LibraryImport("mobi")]\n    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]\n',
)

# Convert 'public static extern' -> 'public static partial'
text = text.replace("    public static extern ", "    public static partial ")

# Under [DisableRuntimeMarshalling], [LibraryImport] requires explicit blittable marshalling for bool parameters/returns.
text = re.sub(
    r'(\[NativeTypeName\("(?:const )?_Bool"\)\] )bool ',
    r'\1[MarshalAs(UnmanagedType.U1)] bool ',
    text,
)
text = re.sub(
    r'(    \[UnmanagedCallConv[^\n]*\n)(\s*\[return: NativeTypeName\("_Bool"\)\]\n)?    public static partial bool ',
    r'\1    [return: MarshalAs(UnmanagedType.U1)]\n    public static partial bool ',
    text,
)

path.write_text(text, encoding="utf-8")
PY

echo "Generated OxyMobi.Native/Generated with [LibraryImport] bindings."
