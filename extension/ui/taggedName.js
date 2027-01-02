import Clutter from 'gi://Clutter';
import GObject from 'gi://GObject';

export const TaggedName = GObject.registerClass(
class HarborTaggedName extends Clutter.Actor {
    _init(name, tag) {
        super._init({clip_to_allocation: true});
        this._name = name;
        this._tag = tag;
        this._expanded = false;
        this.add_child(name);
        this.add_child(tag);
    }

    set expanded(expanded) {
        this._expanded = expanded;
        this.queue_relayout();
    }

    vfunc_get_preferred_width(_forHeight) {
        const [nameMinimum, name] = this._name.get_preferred_width(-1);
        const [, tag] = this._tag.get_preferred_width(-1);
        return [nameMinimum, name + tag];
    }

    vfunc_get_preferred_height(_forWidth) {
        const [, name] = this._name.get_preferred_height(-1);
        const [, tag] = this._tag.get_preferred_height(-1);
        const height = Math.max(name, tag);
        return [height, height];
    }

    vfunc_allocate(box) {
        this.set_allocation(box);
        const [width, height] = box.get_size();
        const [, name] = this._name.get_preferred_width(-1);
        const [, tag] = this._tag.get_preferred_width(-1);
        const hideTag = this._expanded && name <= width && name + tag > width;
        const nameWidth = Math.min(name, hideTag ? width : Math.max(0, width - tag));
        this._place(this._name, 0, nameWidth, height);
        this._place(this._tag, hideTag ? width : nameWidth, tag, height);
    }

    _place(child, x, width, height) {
        const [, natural] = child.get_preferred_height(-1);
        const y = Math.floor((height - natural) / 2);
        child.allocate(new Clutter.ActorBox({x1: x, y1: y, x2: x + width, y2: y + natural}));
    }
});
