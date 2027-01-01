# Read the names of the generated rows in Shapes.antt, including indirect calls.
BEGIN { FS = "\"" }
/^  \("/ {
    if ($2 !~ /^[a-z0-9_]+$/ || seen[$2]++) exit 1
    names[++n] = $2
}
END {
    if (n == 0) exit 1
    print "pub data SysCall : Type 0 where"
    for (i = 1; i <= n; i++) print "  sys_" names[i] " : SysCall"
    print "\nabbrev pub syscall_name : SysCall → String"
    for (i = 1; i <= n; i++) print "syscall_name sys_" names[i] " = \"" names[i] "\""
    print "\nabbrev pub syscalls : List SysCall\nsyscalls = ["
    for (i = 1; i <= n; i++) print "  sys_" names[i] ","
    print "]"
}
