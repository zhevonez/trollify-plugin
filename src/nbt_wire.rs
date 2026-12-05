pub fn build_notice_dialog_packet_payload(
    title: &str,
    body: &str,
    button_label: &str,
    tooltip: &str,
    custom_action_id: &str,
) -> Vec<u8> {
    let mut buf = Vec::with_capacity(256);

    // IdOr::Value -> VarInt 0
    buf.push(0x00);

    // Root nameless Network NBT Compound (MC 1.20.2+)
    buf.push(0x0A);

    write_str_tag(&mut buf, "type", "minecraft:notice");
    write_str_tag(&mut buf, "title", title);
    write_byte_tag(&mut buf, "can_close_with_escape", 1);
    write_str_tag(&mut buf, "after_action", "close");

    // body: list<compound>
    write_tag_header(&mut buf, 0x09, "body");
    buf.push(0x0A); // element type = Compound
    buf.extend_from_slice(&1i32.to_be_bytes());
    write_str_tag(&mut buf, "type", "minecraft:plain_message");
    write_str_tag(&mut buf, "contents", body);
    buf.push(0x00); // end body[0]

    // action: compound (кнопка в notice-диалоге)
    write_tag_header(&mut buf, 0x0A, "action");
    write_str_tag(&mut buf, "label", button_label);
    write_str_tag(&mut buf, "tooltip", tooltip);
    write_int_tag(&mut buf, "width", 200);

    write_tag_header(&mut buf, 0x0A, "action");
    write_str_tag(&mut buf, "type", "minecraft:custom");
    write_str_tag(&mut buf, "id", custom_action_id);
    buf.push(0x00); // end inner action

    buf.push(0x00); // end outer action
    buf.push(0x00); // end root compound

    buf
}

fn write_tag_header(buf: &mut Vec<u8>, tag_type: u8, name: &str) {
    buf.push(tag_type);
    write_nbt_str(buf, name);
}

fn write_nbt_str(buf: &mut Vec<u8>, s: &str) {
    let mut end = s.len().min(u16::MAX as usize);
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    let slice = &s.as_bytes()[..end];
    buf.extend_from_slice(&(slice.len() as u16).to_be_bytes());
    buf.extend_from_slice(slice);
}

fn write_str_tag(buf: &mut Vec<u8>, name: &str, val: &str) {
    write_tag_header(buf, 0x08, name);
    write_nbt_str(buf, val);
}

fn write_byte_tag(buf: &mut Vec<u8>, name: &str, val: i8) {
    write_tag_header(buf, 0x01, name);
    buf.push(val as u8);
}

fn write_int_tag(buf: &mut Vec<u8>, name: &str, val: i32) {
    write_tag_header(buf, 0x03, name);
    buf.extend_from_slice(&val.to_be_bytes());
}