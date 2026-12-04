use thz_lang::{
    audit_source, check_source, doc_source, format_source, run_source, NullHost, ThzError, ThzHost,
};

struct InteractiveHost {
    lines: Vec<String>,
    pos: usize,
}

impl ThzHost for InteractiveHost {
    fn read_file(&mut self, path: &str) -> Result<String, String> {
        Err(format!("missing: {}", path))
    }
    fn write_file(&mut self, _path: &str, data: &str) -> Result<usize, String> {
        Ok(data.len())
    }
    fn file_exists(&self, _path: &str) -> bool {
        false
    }
    fn sha256_hex(&self, text: &str) -> String {
        NullHost.sha256_hex(text)
    }
    fn sysctl_get(&self, _key: &str) -> Option<String> {
        None
    }
    fn uptime_secs(&self) -> u64 {
        42
    }
    fn read_line(&mut self) -> Option<String> {
        let out = self.lines.get(self.pos).cloned();
        self.pos += 1;
        out
    }
}

#[test]
fn upstream_02_03_04_types_enums_and_control_flow() {
    let src = r#"
PROGRAMA EnumeracoesETipos

ENUMERACAO Status
    RASCUNHO
    ATIVO
    ARQUIVADO
FIM_ENUMERACAO

ESTRUTURA Tarefa
    titulo : TEXTO
    status : Status
    INVARIANTE titulo <> ""
FIM_ESTRUTURA

PROCEDIMENTO Descrever(t: Tarefa)
INICIO
    SE t.status = ATIVO
        EXIBA t.titulo + " -> ATIVO"
    SENAO
        EXIBA t.titulo + " -> OUTRO"
    FIM_SE
FIM

PROCEDIMENTO Principal()
INICIO
    VARIAVEL t : Tarefa <- CRIAR Tarefa(titulo: "Audit", status: ATIVO)
    Descrever(t)
    t.status <- ARQUIVADO
    Descrever(t)
    PARA i DE 10 ATE 30 PASSO 10
        EXIBA "Tick " + i
    FIM_PARA
FIM
FIM_PROGRAMA
"#;
    let mut host = NullHost;
    let rep = run_source(src, &mut host, 50_000).unwrap();
    assert!(rep.output.contains("Audit -> ATIVO"));
    assert!(rep.output.contains("Audit -> OUTRO"));
    assert!(rep.output.contains("Tick 20"));

    // Invariant violation on mutation
    let bad = r#"
PROGRAMA InvBad
ESTRUTURA Conta
    saldo : DECIMAL(14, 2)
    INVARIANTE saldo >= 0.00
FIM_ESTRUTURA
PROCEDIMENTO Principal()
INICIO
    VARIAVEL c : Conta <- CRIAR Conta(saldo: 10.00)
    c.saldo <- -5.00
FIM
FIM_PROGRAMA
"#;
    assert!(matches!(
        run_source(bad, &mut host, 10_000),
        Err(ThzError::ContractViolation(_))
    ));
}

#[test]
fn upstream_05_decimal_financeiro_exact_and_bankers_rounding() {
    let src = r#"
PROGRAMA DecimalFinanceiro
PROCEDIMENTO Principal()
INICIO
    VARIAVEL a : DECIMAL(10, 4) <- 0.1000
    VARIAVEL b : DECIMAL(10, 4) <- 0.2000
    EXIBA "0.1 + 0.2 = " + (a + b)

    VARIAVEL preco : DECIMAL(12, 4) <- 150.5000
    VARIAVEL qtd   : NATURAL32 <- 3
    VARIAVEL bruto : DECIMAL(14, 4) <- qtd * preco
    EXIBA "3 x 150.5000 = " + bruto

    EXIBA "1.005 -> " + MATEMATICA.arredondar(1.005, 2)
    EXIBA "1.015 -> " + MATEMATICA.arredondar(1.015, 2)
    EXIBA "raiz(81) = " + MATEMATICA.raiz(81)
    EXIBA "potencia(5, 4) = " + MATEMATICA.potencia(5, 4)
FIM
FIM_PROGRAMA
"#;
    let mut host = NullHost;
    let rep = run_source(src, &mut host, 50_000).unwrap();
    assert!(rep.output.contains("0.1 + 0.2 = 0.3000"), "{}", rep.output);
    assert!(rep.output.contains("3 x 150.5000 = 451.5000"), "{}", rep.output);
    assert!(rep.output.contains("1.005 -> 1.00"), "{}", rep.output);
    assert!(rep.output.contains("1.015 -> 1.02"), "{}", rep.output);
    assert!(rep.output.contains("raiz(81) = 9"), "{}", rep.output);
    assert!(rep.output.contains("potencia(5, 4) = 625"), "{}", rep.output);
}

#[test]
fn upstream_06_texto_and_data_stdlib() {
    let src = r#"
PROGRAMA TextoEDatas
PROCEDIMENTO Principal()
INICIO
    VARIAVEL bruto : TEXTO <- "  Sistema Corporativo THZ  "
    EXIBA "Comprimento: " + TEXTO.comprimento(bruto)
    EXIBA "Aparado: '" + TEXTO.aparar(bruto) + "'"
    EXIBA "Subtexto: " + TEXTO.subtexto("THZ-LANG", 0, 3)
    EXIBA "Juntar: " + TEXTO.juntar(["THZ", "LANG", "3.0"], ".")
    EXIBA "Dividir[1]: " + TEXTO.dividir("thz;lang;engine", ";")[1]

    VARIAVEL d : DATA <- DATA.criar(2026, 9, 1)
    VARIAVEL d2 : DATA <- DATA.adicionarDias(d, 30)
    EXIBA "Diff: " + DATA.diferencaDias(d2, d)
    EXIBA "Ano: " + DATA.ano(d)
FIM
FIM_PROGRAMA
"#;
    let mut host = NullHost;
    let rep = run_source(src, &mut host, 50_000).unwrap();
    assert!(rep.output.contains("Aparado: 'Sistema Corporativo THZ'"));
    assert!(rep.output.contains("Subtexto: THZ"));
    assert!(rep.output.contains("Juntar: THZ.LANG.3.0"));
    assert!(rep.output.contains("Dividir[1]: lang"));
    assert!(rep.output.contains("Diff: 30"));
    assert!(rep.output.contains("Ano: 2026"));
}

#[test]
fn upstream_07_08_11_resultado_simd_and_idempotencia() {
    let src_ddd = r#"
PROGRAMA ResultadoDDD
ENUMERACAO StatusPedido
    APROVADO
    REJEITADO
FIM_ENUMERACAO

ESTRUTURA Pedido
    codigo      : TEXTO
    valor_total : DECIMAL(14, 2)
    status      : StatusPedido
FIM_ESTRUTURA

REGRA_NEGOCIO ClassificacaoPedidos
    CONTRATO_ENTRADA
        EXIGE pedido.valor_total >= 0.00
        EXIGE pedido.codigo <> ""
    FIM_CONTRATO_ENTRADA
    OPERACAO Classificar(pedido: FATIA[Pedido]) : RESULTADO[StatusPedido, TEXTO]
    INICIO
        VETORIZAR_PARA p EM pedido PASSO_SIMD 8
            SE p.valor_total > 100.00
                p.status <- APROVADO
                RETORNE APROVADO
            SENAO
                FALHAR_COM "Abaixo do minimo"
            FIM_SE
        FIM_PARA
        FALHAR_COM "Vazio"
    FIM
FIM_REGRA_NEGOCIO

PROCEDIMENTO Principal()
INICIO
    VARIAVEL ok : FATIA[Pedido] <- [CRIAR Pedido(codigo: "P1", valor_total: 250.00, status: REJEITADO)]
    VARIAVEL bad : FATIA[Pedido] <- [CRIAR Pedido(codigo: "P2", valor_total: 10.00, status: REJEITADO)]
    EXIBA "R1=" + Classificar(ok)
    EXIBA "R2=" + Classificar(bad)
FIM
FIM_PROGRAMA
"#;
    let mut host = NullHost;
    let rep = run_source(src_ddd, &mut host, 50_000).unwrap();
    assert!(rep.output.contains("R1=SUCESSO(APROVADO)"), "{}", rep.output);
    assert!(rep.output.contains("R2=ERRO(Abaixo do minimo)"), "{}", rep.output);

    let src_idemp = r#"
PROGRAMA Idemp
REGRA_NEGOCIO Pix
    IDEMPOTENTE: VERDADEIRO
    CHAVE_IDEMPOTENCIA: "PIX-9988"
    CONTRATO_ENTRADA
        EXIGE v > 0.00
    FIM_CONTRATO_ENTRADA
    CONTRATO_SAIDA
        GARANTE RESULTADO >= v
    FIM_CONTRATO_SAIDA
    OPERACAO IDEMPOTENTE Liquidar(v: DECIMAL(12, 2), tx: DECIMAL(12, 2)) : DECIMAL(12, 2)
    INICIO
        EXIBA "EXEC"
        RETORNE v + tx
    FIM
FIM_REGRA_NEGOCIO
PROCEDIMENTO Principal()
INICIO
    VARIAVEL r1 : DECIMAL(12, 2) <- Pix.Liquidar(1500.00, 12.50)
    VARIAVEL r2 : DECIMAL(12, 2) <- Pix.Liquidar(1500.00, 12.50)
    EXIBA "EQ=" + (r1 = r2) + " VAL=" + r1
FIM
FIM_PROGRAMA
"#;
    let rep2 = run_source(src_idemp, &mut host, 50_000).unwrap();
    assert_eq!(rep2.output.matches("EXEC").count(), 1, "idempotency must memoize 2nd call");
    assert!(rep2.output.contains("EQ=VERDADEIRO VAL=1512.50"));
}

#[test]
fn upstream_10_interactive_ler_and_sintaxe_enxuta() {
    let src_ler = r#"
PROGRAMA Entrada
PROCEDIMENTO Principal()
INICIO
    VARIAVEL nome : TEXTO <- ""
    LER nome
    VARIAVEL n : NATURAL32 <- 0
    LER n
    EXIBA "Ola " + nome + " n=" + n
FIM
FIM_PROGRAMA
"#;
    let mut ihost = InteractiveHost {
        lines: vec!["Maria".into(), "3".into()],
        pos: 0,
    };
    let rep = run_source(src_ler, &mut ihost, 20_000).unwrap();
    assert!(rep.output.contains("Ola Maria n=3"));

    let src_enxuta = r#"
programa EnxutoDemo:
    funcao calcular_total(qtd: INTEIRO32, unit: INTEIRO32) -> INTEIRO32:
        total := qtd * unit
        retorne total

    procedimento Principal():
        acumulado: INTEIRO32 := 0
        para n de 1 ate 5:
            acumulado = acumulado + n
        se acumulado == 15:
            res := calcular_total(3, 25)
            exiba f"OK:{res}"
        senao:
            exiba "ERR"
"#;
    let mut host = NullHost;
    let rep_enx = run_source(src_enxuta, &mut host, 20_000).unwrap();
    assert!(rep_enx.output.contains("OK:75"), "{}", rep_enx.output);

    let bad_indent = "programa Bad:\n\tprocedimento Principal():\n\t\texiba 1\n";
    assert!(matches!(
        check_source(bad_indent),
        Err(ThzError::ParseError(_))
    ));
}

#[test]
fn upstream_dual_dialect_curly_linq_cobol_and_platform_limits() {
    let mut host = NullHost;

    // EN-US dialect with curly braces
    let en_us = r#"
lang enus
PROGRAM InvoiceProc {
    ARCHITECTURE_METADATA {
        DOMAIN: "Billing"
        VERSION: "2.0.0"
    }
    BUSINESS_RULE DiscountRule {
        REQUIRES price >= 0.00
        OPERATION Apply(price: DECIMAL(10, 2)): DECIMAL(10, 2) {
            IF price > 100.00 {
                RETURN price * 0.90
            } ELSE {
                RETURN price
            }
        }
    }
    PROCEDURE Main() {
        DISPLAY "Total=" + Apply(200.00)
    }
}
"#;
    let rep_en = run_source(en_us, &mut host, 20_000).unwrap();
    assert!(rep_en.output.contains("Total=180.00"), "{}", rep_en.output);

    // Reject unknown dialect & mixed dialect
    assert!(matches!(
        check_source("lang espanhol\nPROGRAMA X\nFIM_PROGRAMA"),
        Err(ThzError::ParseError(_))
    ));
    assert!(matches!(
        check_source("lang ptbr\nPROGRAM Errado { }"),
        Err(ThzError::ParseError(_))
    ));

    // CONSULTAR (LINQ) + FATIA.adicionar immutability
    let linq = r#"
PROGRAMA TesteLinq
ESTRUTURA Cliente
    nome   : TEXTO
    limite : DECIMAL(12, 2)
FIM_ESTRUTURA
PROCEDIMENTO Principal()
INICIO
    VARIAVEL base : FATIA[INTEIRO] <- [10]
    VARIAVEL amp  : FATIA[INTEIRO] <- FATIA.adicionar(base, 20)
    EXIBA "SZ=" + FATIA.tamanho(base) + "/" + FATIA.tamanho(amp)

    VARIAVEL lista : FATIA[Cliente] <- [
        CRIAR Cliente(nome: "Carlos", limite: 1500.00),
        CRIAR Cliente(nome: "Ana", limite: 8000.00),
        CRIAR Cliente(nome: "Bruno", limite: 5000.00)
    ]
    VARIAVEL vip : FATIA[Cliente] <- CONSULTAR DE lista ONDE limite >= 5000.00 ORDENAR_POR nome ASC LIMITE 1
    EXIBA "TOP=" + vip[0].nome
FIM
FIM_PROGRAMA
"#;
    let rep_linq = run_source(linq, &mut host, 30_000).unwrap();
    assert!(rep_linq.output.contains("SZ=1/2"), "{}", rep_linq.output);
    assert!(rep_linq.output.contains("TOP=Ana"), "{}", rep_linq.output);

    // Embedded BLOCO_COBOL
    let cobol = r#"
PROGRAMA DemoCobol
BLOCO_COBOL
    IDENTIFICATION DIVISION.
    PROGRAM-ID. CALC-TARIFA.
    DATA DIVISION.
    LINKAGE SECTION.
    01 LK-SALDO     PIC S9(11)V99 COMP-3.
    01 LK-TARIFA    PIC S9(7)V99 COMP-3.
    PROCEDURE DIVISION USING LK-SALDO LK-TARIFA.
        IF LK-SALDO < 1000.00
            MOVE 25.50 TO LK-TARIFA
        ELSE
            MOVE 10.00 TO LK-TARIFA
        END-IF.
        GOBACK.
FIM_BLOCO_COBOL
PROCEDIMENTO Principal()
INICIO
    VARIAVEL tarifa : DECIMAL(10, 2) <- 0.00
    COBOL.CALC_TARIFA(850.00, tarifa)
    EXIBA "Tarifa: " + tarifa
FIM
FIM_PROGRAMA
"#;
    let rep_cobol = run_source(cobol, &mut host, 20_000).unwrap();
    assert!(rep_cobol.output.contains("Tarifa: 25.50"), "{}", rep_cobol.output);

    // Brasil, Security, Tooling, and PlatformLimitation
    let sec_br = r#"
PROGRAMA SecBr
PROCEDIMENTO Principal()
INICIO
    VARIAVEL c : TEXTO <- SEGURANCA.chacha20("segredo", "chave-mest")
    VARIAVEL d : TEXTO <- SEGURANCA.descriptografarChaCha20(c, "chave-mest")
    EXIBA "DEC=" + d + " CPF=" + DADOS.validarCpf("52998224725") + " UF=" + BRASIL.regiaoUf("SP")
FIM
FIM_PROGRAMA
"#;
    let rep_sec = run_source(sec_br, &mut host, 20_000).unwrap();
    assert!(
        rep_sec.output.contains("DEC=segredo CPF=VERDADEIRO UF=Sudeste"),
        "{}",
        rep_sec.output
    );

    assert!(format_source(sec_br, false).unwrap().contains("programa SecBr:"));
    assert!(audit_source(sec_br, true).unwrap().contains("\"programa\":\"SecBr\""));
    assert!(doc_source(sec_br).unwrap().contains("# Módulo `SecBr`"));

    let webview = "WEBVIEW.iniciar(\"http://localhost\")";
    assert!(matches!(
        run_source(webview, &mut host, 10_000),
        Err(ThzError::PlatformLimitation(_))
    ));
}
