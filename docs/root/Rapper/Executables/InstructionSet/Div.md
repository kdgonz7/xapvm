# Div (`Instr::Div`)

Pops two numbers from the stack and pushes the quotient of both.

> [!NOTE]
> This instruction causes an error if `b == 0`. The VM state is safe but will halt execution early to prevent further issues and memory violations.
