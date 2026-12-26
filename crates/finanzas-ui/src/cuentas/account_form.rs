use super::{
    form::{self, Emphasis},
    state::{self, AccountField},
    texts,
};
use akashic_ui::{
    metrics::*,
    selector::{Choice, Selector},
};
use finanzas_contract::{Entity as Bank, NewAccount};
use gpui_kit::base::Input;
use gpui_kit::base::input::InputState;
use gpui_kit::{prelude::*, *};

const KINDS: [&str; 5] = [
    "savings",
    "checking",
    "credit_card",
    "debit_card",
    "digital_wallet",
];
const CURRENCIES: [&str; 2] = ["CRC", "USD"];

pub(crate) struct AccountForm {
    entity: Entity<Selector>,
    alias: Entity<InputState>,
    kind: Entity<Selector>,
    currency: Entity<Selector>,
    last4: Entity<InputState>,
    mailbox: Entity<InputState>,
    save: FocusHandle,
    cancel: FocusHandle,
}

fn entity_choice(bank: &Bank) -> Choice {
    Choice {
        value: bank.id.clone(),
        label: bank.name.clone(),
        detail: Some(bank.senders.join(", ")),
    }
}

fn code_choice(code: &str, label: &str) -> Choice {
    Choice {
        value: code.into(),
        label: label.into(),
        detail: None,
    }
}

fn selector<V: 'static>(
    id: &'static str,
    label: &'static str,
    choices: Vec<Choice>,
    cx: &mut Context<V>,
) -> Entity<Selector> {
    cx.new(|cx| Selector::new(id, label, texts::CHOOSE, choices, cx))
}

fn text_input<V: 'static>(
    id: &'static str,
    label: &'static str,
    window: &mut Window,
    cx: &mut Context<V>,
) -> Entity<InputState> {
    let input = cx.new(|cx| InputState::new(window, cx));
    input.update(cx, |input, _| {
        input.set_editor_style(form::ink());
        input.set_accessibility(form::accessibility(Role::TextInput, id, label));
    });
    input
}

fn framed(id: &'static str, label: &'static str, input: &Entity<InputState>, cx: &App) -> Div {
    let focus = input.read(cx).focus_handle(cx);
    form::field(id, label, focus, Input::new(input))
}

/// What the list sends: nothing chosen is an empty text, for the API to reject.
fn chosen(list: &Entity<Selector>, cx: &App) -> String {
    list.read(cx).value().unwrap_or_default().to_string()
}

impl AccountForm {
    pub(crate) fn new<V: 'static>(
        banks: &[Bank],
        window: &mut Window,
        cx: &mut Context<V>,
    ) -> Self {
        crate::setup::init_once(cx);
        let banks = banks.iter().map(entity_choice).collect();
        let kinds = KINDS.map(|code| code_choice(code, texts::kind_name(code)));
        let currencies = CURRENCIES.map(|code| code_choice(code, code));
        Self {
            entity: selector("cuenta-entidad", texts::ENTITY, banks, cx),
            alias: text_input("cuenta-alias", texts::ALIAS, window, cx),
            kind: selector("cuenta-tipo", texts::KIND, kinds.into(), cx),
            currency: selector("cuenta-moneda", texts::CURRENCY, currencies.into(), cx),
            last4: text_input("cuenta-ultimos4", texts::LAST4, window, cx),
            mailbox: text_input("cuenta-buzon", texts::MAILBOX, window, cx),
            save: cx.focus_handle().tab_stop(true),
            cancel: cx.focus_handle().tab_stop(true),
        }
    }

    /// Everything as written: the API is the one that validates and trims.
    pub(crate) fn account(&self, cx: &App) -> NewAccount {
        let written = |input: &Entity<InputState>| input.read(cx).value().to_string();
        NewAccount {
            entity_id: chosen(&self.entity, cx),
            alias: written(&self.alias),
            kind: chosen(&self.kind, cx),
            currency: chosen(&self.currency, cx),
            last4: Some(written(&self.last4)),
            mailbox: Some(written(&self.mailbox)),
        }
    }

    pub(crate) fn is_untouched(&self, cx: &App) -> bool {
        state::untouched_account(&self.account(cx))
    }

    pub(crate) fn focus(&self, field: AccountField, window: &mut Window, cx: &mut App) {
        match field {
            AccountField::Entity => self.entity.update(cx, |s, cx| s.focus(window, cx)),
            AccountField::Alias => self.alias.update(cx, |s, cx| s.focus(window, cx)),
            AccountField::Kind => self.kind.update(cx, |s, cx| s.focus(window, cx)),
            AccountField::Currency => self.currency.update(cx, |s, cx| s.focus(window, cx)),
            AccountField::Last4 => self.last4.update(cx, |s, cx| s.focus(window, cx)),
            AccountField::Mailbox => self.mailbox.update(cx, |s, cx| s.focus(window, cx)),
            AccountField::Save => window.focus(&self.save, cx),
        }
    }

    pub(crate) fn render(
        &self,
        status: Option<String>,
        cx: &App,
        save: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        cancel: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Div {
        let short = |share| div().flex_none().w(relative(share));
        let row = div().flex().gap(px(SPACING[2]));
        let row = row.child(div().flex_1().min_w(px(0.)).child(self.kind.clone()));
        let row = row.child(short(SHORT_FIELD_SHARE).child(self.currency.clone()));
        let last4 = framed("cuenta-ultimos4", texts::LAST4, &self.last4, cx);
        let row = row.child(short(LAST4_FIELD_SHARE).child(last4));
        let save = form::button(
            "guardar-cuenta",
            texts::SAVE,
            Emphasis::Primary,
            &self.save,
            save,
        );
        let cancel = form::button(
            "cancelar-cuenta",
            texts::CANCEL,
            Emphasis::Secondary,
            &self.cancel,
            cancel,
        );
        let fields = form::column().child(self.entity.clone());
        let fields = fields.child(framed("cuenta-alias", texts::ALIAS, &self.alias, cx));
        let mailbox = framed("cuenta-buzon", texts::MAILBOX, &self.mailbox, cx);
        let fields = fields.child(row).child(mailbox);
        let buttons = [save.into_any_element(), cancel.into_any_element()];
        form::footer(fields, "cuenta-estado", status, buttons)
    }
}
